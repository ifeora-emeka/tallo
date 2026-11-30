//! Rust side of the POC bridge: decode a mutation batch and apply it to a tree,
//! rejecting malformed input instead of panicking (ARCHITECTURE §7.4).
//!
//! Wire format (little-endian; `str` = u32 byte length + UTF-8):
//! - 1 `Create`        id:u32 host:u8
//! - 2 `CreateText`    id:u32 text:str
//! - 3 `AppendChild`   parent:u32 child:u32          (moves the child if already parented)
//! - 4 `InsertBefore`  parent:u32 child:u32 before:u32
//! - 5 `RemoveChild`   parent:u32 child:u32
//! - 6 `SetText`       id:u32 text:str
//! - 7 `SetProps`      id:u32 count:u16 { key:str tag:u8 value }  tag 0 remove, 1 false, 2 true, 3 f64, 4 str
//! - 8 `SetEventMask`  id:u32 mask:u32
//! - 9 `Dispose`       id:u32                        (recursive; node must already be detached)
//! - 255 `Commit`      commit_id:u32                 (must end the batch)

use std::collections::BTreeMap;

pub const OP_CREATE: u8 = 1;
pub const OP_CREATE_TEXT: u8 = 2;
pub const OP_APPEND_CHILD: u8 = 3;
pub const OP_INSERT_BEFORE: u8 = 4;
pub const OP_REMOVE_CHILD: u8 = 5;
pub const OP_SET_TEXT: u8 = 6;
pub const OP_SET_PROPS: u8 = 7;
pub const OP_SET_EVENT_MASK: u8 = 8;
pub const OP_DISPOSE: u8 = 9;
pub const OP_COMMIT: u8 = 255;

pub const HOST_ROOT: u8 = 0;
pub const HOST_BOX: u8 = 1;
pub const HOST_TEXT_NODE: u8 = u8::MAX;

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated { at: usize },
    UnknownOp { op: u8, at: usize },
    UnknownPropTag { tag: u8, at: usize },
    DuplicateId(u32),
    UnknownId(u32),
    NotAChild { parent: u32, child: u32 },
    Cycle { parent: u32, child: u32 },
    NotText(u32),
    DisposeAttached(u32),
    InvalidUtf8 { at: usize },
    MissingCommit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Prop {
    Bool(bool),
    Number(f64),
    Str(String),
}

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub host: u8,
    pub parent: Option<u32>,
    pub children: Vec<u32>,
    pub text: Option<String>,
    pub props: BTreeMap<String, Prop>,
    pub event_mask: u32,
}

/// Per-batch statistics: how many of each op the batch contained.
#[derive(Debug, Default, Clone, Copy)]
pub struct BatchStats {
    pub ops: usize,
    pub creates: usize,
    pub moves: usize,
    pub removes: usize,
    pub prop_sets: usize,
    pub text_sets: usize,
    pub disposes: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Tree {
    // Dense by id: ids are small, allocated sequentially in JS.
    nodes: Vec<Option<Node>>,
    pub last_commit: Option<u32>,
}

impl Tree {
    pub fn len(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).and_then(Option::as_ref)
    }

    /// First node (in id order) whose string prop `key` equals `value`.
    pub fn find_by_prop(&self, key: &str, value: &str) -> Option<u32> {
        self.nodes.iter().enumerate().find_map(|(i, n)| {
            let n = n.as_ref()?;
            matches!(n.props.get(key), Some(Prop::Str(s)) if s == value).then_some(i as u32)
        })
    }

    /// Concatenated text of a subtree, in child order.
    pub fn text_content(&self, id: u32) -> String {
        let mut out = String::new();
        self.collect_text(id, &mut out);
        out
    }

    fn collect_text(&self, id: u32, out: &mut String) {
        if let Some(n) = self.node(id) {
            if let Some(t) = &n.text {
                out.push_str(t);
            }
            for &c in &n.children {
                self.collect_text(c, out);
            }
        }
    }

    /// Checks parent/child links agree, and every live node is reachable from a root.
    /// Returns the number of unreachable (leaked) nodes.
    pub fn check_invariants(&self) -> Result<usize, String> {
        // O(nodes + edges): every listed child points back to its parent, and the number of
        // parented nodes equals the number of child entries (so no node claims a parent
        // that doesn't list it). The traversal from roots then catches duplicates and leaks.
        let mut reachable = vec![false; self.nodes.len()];
        let mut stack: Vec<u32> = Vec::new();
        let (mut edges, mut parented) = (0usize, 0usize);
        for (i, n) in self.nodes.iter().enumerate() {
            let Some(n) = n else { continue };
            for &c in &n.children {
                edges += 1;
                match self.node(c) {
                    Some(child) if child.parent == Some(i as u32) => {}
                    _ => {
                        return Err(format!(
                            "node {i} lists child {c} whose parent link disagrees"
                        ));
                    }
                }
            }
            if let Some(p) = n.parent {
                parented += 1;
                if self.node(p).is_none() {
                    return Err(format!("node {i} has a disposed parent {p}"));
                }
            }
            if n.host == HOST_ROOT {
                stack.push(i as u32);
            }
        }
        if edges != parented {
            return Err(format!(
                "{edges} child entries but {parented} parented nodes"
            ));
        }
        while let Some(id) = stack.pop() {
            if std::mem::replace(&mut reachable[id as usize], true) {
                return Err(format!("node {id} reached twice: cycle or shared child"));
            }
            if let Some(n) = self.node(id) {
                stack.extend(n.children.iter().copied());
            }
        }
        Ok(self
            .nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| n.is_some() && !reachable[*i])
            .count())
    }

    fn get_mut(&mut self, id: u32) -> Result<&mut Node, DecodeError> {
        self.nodes
            .get_mut(id as usize)
            .and_then(Option::as_mut)
            .ok_or(DecodeError::UnknownId(id))
    }

    fn insert(&mut self, id: u32, node: Node) -> Result<(), DecodeError> {
        let i = id as usize;
        if i >= self.nodes.len() {
            self.nodes.resize_with(i + 1, || None);
        }
        if self.nodes[i].is_some() {
            return Err(DecodeError::DuplicateId(id));
        }
        self.nodes[i] = Some(node);
        Ok(())
    }

    fn detach(&mut self, child: u32) -> Result<bool, DecodeError> {
        let Some(old) = self.get_mut(child)?.parent.take() else {
            return Ok(false);
        };
        if let Ok(p) = self.get_mut(old) {
            p.children.retain(|&c| c != child);
        }
        Ok(true)
    }

    fn is_ancestor(&self, ancestor: u32, mut node: u32) -> bool {
        loop {
            if node == ancestor {
                return true;
            }
            match self.node(node).and_then(|n| n.parent) {
                Some(p) => node = p,
                None => return false,
            }
        }
    }

    /// Inserts `child` under `parent` before `before` (or at the end). DOM semantics:
    /// an already-parented child is moved.
    fn attach(
        &mut self,
        parent: u32,
        child: u32,
        before: Option<u32>,
    ) -> Result<bool, DecodeError> {
        self.get_mut(parent)?;
        self.get_mut(child)?;
        if self.is_ancestor(child, parent) {
            return Err(DecodeError::Cycle { parent, child });
        }
        let moved = self.detach(child)?;
        let p = self.get_mut(parent)?;
        let at = match before {
            Some(b) => p
                .children
                .iter()
                .position(|&c| c == b)
                .ok_or(DecodeError::NotAChild { parent, child: b })?,
            None => p.children.len(),
        };
        p.children.insert(at, child);
        self.get_mut(child)?.parent = Some(parent);
        Ok(moved)
    }

    /// Applies one batch atomically: on error the tree is left unchanged.
    pub fn apply(&mut self, bytes: &[u8]) -> Result<BatchStats, DecodeError> {
        // Cloning is a POC shortcut for atomicity; the real runtime validates before mutating.
        let mut staged = self.clone();
        let stats = staged.apply_inner(bytes)?;
        *self = staged;
        Ok(stats)
    }

    /// Applies a batch to a tree nobody else observes (no rollback needed).
    pub fn apply_fresh(bytes: &[u8]) -> Result<(Tree, BatchStats), DecodeError> {
        let mut t = Tree::default();
        let stats = t.apply_inner(bytes)?;
        Ok((t, stats))
    }

    fn apply_inner(&mut self, bytes: &[u8]) -> Result<BatchStats, DecodeError> {
        let mut r = Reader { bytes, pos: 0 };
        let mut s = BatchStats::default();
        while r.pos < bytes.len() {
            let at = r.pos;
            s.ops += 1;
            match r.u8()? {
                OP_CREATE => {
                    let id = r.u32()?;
                    let host = r.u8()?;
                    self.insert(
                        id,
                        Node {
                            host,
                            ..Node::default()
                        },
                    )?;
                    s.creates += 1;
                }
                OP_CREATE_TEXT => {
                    let id = r.u32()?;
                    let text = r.str()?;
                    let node = Node {
                        host: HOST_TEXT_NODE,
                        text: Some(text),
                        ..Node::default()
                    };
                    self.insert(id, node)?;
                    s.creates += 1;
                }
                OP_APPEND_CHILD => {
                    let (parent, child) = (r.u32()?, r.u32()?);
                    s.moves += usize::from(self.attach(parent, child, None)?);
                }
                OP_INSERT_BEFORE => {
                    let (parent, child, before) = (r.u32()?, r.u32()?, r.u32()?);
                    s.moves += usize::from(self.attach(parent, child, Some(before))?);
                }
                OP_REMOVE_CHILD => {
                    let (parent, child) = (r.u32()?, r.u32()?);
                    if self.get_mut(child)?.parent != Some(parent) {
                        return Err(DecodeError::NotAChild { parent, child });
                    }
                    self.detach(child)?;
                    s.removes += 1;
                }
                OP_SET_TEXT => {
                    let id = r.u32()?;
                    let text = r.str()?;
                    let n = self.get_mut(id)?;
                    if n.host != HOST_TEXT_NODE {
                        return Err(DecodeError::NotText(id));
                    }
                    n.text = Some(text);
                    s.text_sets += 1;
                }
                OP_SET_PROPS => {
                    let id = r.u32()?;
                    let count = r.u16()?;
                    let mut changes = Vec::with_capacity(count as usize);
                    for _ in 0..count {
                        let key = r.str()?;
                        let tag_at = r.pos;
                        let value = match r.u8()? {
                            0 => None,
                            1 => Some(Prop::Bool(false)),
                            2 => Some(Prop::Bool(true)),
                            3 => Some(Prop::Number(r.f64()?)),
                            4 => Some(Prop::Str(r.str()?)),
                            tag => return Err(DecodeError::UnknownPropTag { tag, at: tag_at }),
                        };
                        changes.push((key, value));
                    }
                    let n = self.get_mut(id)?;
                    for (k, v) in changes {
                        match v {
                            Some(v) => n.props.insert(k, v),
                            None => n.props.remove(&k),
                        };
                    }
                    s.prop_sets += 1;
                }
                OP_SET_EVENT_MASK => {
                    let id = r.u32()?;
                    let mask = r.u32()?;
                    self.get_mut(id)?.event_mask = mask;
                }
                OP_DISPOSE => {
                    let id = r.u32()?;
                    if self.get_mut(id)?.parent.is_some() {
                        return Err(DecodeError::DisposeAttached(id));
                    }
                    let mut stack = vec![id];
                    while let Some(n) = stack.pop() {
                        if let Some(node) = self.nodes.get_mut(n as usize).and_then(Option::take) {
                            stack.extend(node.children);
                            s.disposes += 1;
                        }
                    }
                }
                OP_COMMIT => {
                    self.last_commit = Some(r.u32()?);
                    if r.pos != bytes.len() {
                        return Err(DecodeError::Truncated { at: r.pos });
                    }
                    return Ok(s);
                }
                op => return Err(DecodeError::UnknownOp { op, at }),
            }
        }
        Err(DecodeError::MissingCommit)
    }

    /// Checks the shape POC D's `buildTree` promises: root -> rows -> one non-empty text each.
    pub fn is_list_of(&self, root: u32, rows: usize) -> bool {
        let Some(r) = self.node(root) else {
            return false;
        };
        r.host == HOST_ROOT
            && r.parent.is_none()
            && r.children.len() == rows
            && r.children.iter().all(|&row| {
                let Some(n) = self.node(row) else {
                    return false;
                };
                n.host == HOST_BOX
                    && n.parent == Some(root)
                    && matches!(n.children.as_slice(), [t] if self
                        .node(*t)
                        .and_then(|t| t.text.as_deref())
                        .is_some_and(|s| !s.is_empty()))
            })
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or(DecodeError::Truncated { at: self.pos })?;
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f64(&mut self) -> Result<f64, DecodeError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(f64::from_le_bytes(a))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let len = self.u32()? as usize;
        let at = self.pos;
        let b = self.take(len)?;
        String::from_utf8(b.to_vec()).map_err(|_| DecodeError::InvalidUtf8 { at })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct B(Vec<u8>);
    impl B {
        fn op(mut self, op: u8, ids: &[u32]) -> Self {
            self.0.push(op);
            for id in ids {
                self.0.extend(id.to_le_bytes());
            }
            self
        }
        fn host(mut self, h: u8) -> Self {
            self.0.push(h);
            self
        }
        fn str(mut self, s: &str) -> Self {
            self.0.extend((s.len() as u32).to_le_bytes());
            self.0.extend(s.as_bytes());
            self
        }
        fn commit(self, id: u32) -> Vec<u8> {
            self.op(OP_COMMIT, &[id]).0
        }
    }

    /// root(1) -> box(2) -> text(3 "hi!"), box(4)
    fn base() -> B {
        B::default()
            .op(OP_CREATE, &[1])
            .host(HOST_ROOT)
            .op(OP_CREATE, &[2])
            .host(HOST_BOX)
            .op(OP_CREATE_TEXT, &[3])
            .str("hi!")
            .op(OP_CREATE, &[4])
            .host(HOST_BOX)
            .op(OP_APPEND_CHILD, &[2, 3])
            .op(OP_APPEND_CHILD, &[1, 2])
            .op(OP_APPEND_CHILD, &[1, 4])
    }

    #[test]
    fn applies_valid_batch() {
        let mut t = Tree::default();
        let s = t.apply(&base().commit(7)).unwrap();
        assert_eq!((s.ops, s.creates), (8, 4));
        assert_eq!(t.len(), 4);
        assert_eq!(t.last_commit, Some(7));
        assert_eq!(t.text_content(1), "hi!");
        assert_eq!(t.check_invariants(), Ok(0));
    }

    #[test]
    fn every_truncation_is_an_error_not_a_panic() {
        let b = base().commit(1);
        for cut in 0..b.len() {
            assert!(
                Tree::default().apply(&b[..cut]).is_err(),
                "cut at {cut} accepted"
            );
        }
    }

    #[test]
    fn failed_batch_leaves_tree_unchanged() {
        let mut t = Tree::default();
        t.apply(&base().commit(1)).unwrap();
        let bad = B::default()
            .op(OP_SET_TEXT, &[3])
            .str("changed")
            .op(OP_APPEND_CHILD, &[9, 9])
            .commit(2);
        assert_eq!(t.apply(&bad).unwrap_err(), DecodeError::UnknownId(9));
        assert_eq!(t.text_content(1), "hi!");
        assert_eq!(t.last_commit, Some(1));
    }

    #[test]
    fn insert_before_moves_and_rejects_cycles() {
        let mut t = Tree::default();
        t.apply(&base().commit(1)).unwrap();
        // Move box 4 before box 2 (keyed reorder).
        let s = t
            .apply(&B::default().op(OP_INSERT_BEFORE, &[1, 4, 2]).commit(2))
            .unwrap();
        assert_eq!(s.moves, 1);
        assert_eq!(t.node(1).unwrap().children, vec![4, 2]);
        // Appending the root under its own descendant is a cycle.
        let err = t
            .apply(&B::default().op(OP_APPEND_CHILD, &[2, 1]).commit(3))
            .unwrap_err();
        assert_eq!(
            err,
            DecodeError::Cycle {
                parent: 2,
                child: 1
            }
        );
        assert_eq!(t.check_invariants(), Ok(0));
    }

    #[test]
    fn remove_then_dispose_leaves_no_leaks() {
        let mut t = Tree::default();
        t.apply(&base().commit(1)).unwrap();
        // Dispose of an attached node is rejected: it would leave a dangling child link.
        let err = t
            .apply(&B::default().op(OP_DISPOSE, &[2]).commit(2))
            .unwrap_err();
        assert_eq!(err, DecodeError::DisposeAttached(2));
        let b = B::default()
            .op(OP_REMOVE_CHILD, &[1, 2])
            .op(OP_DISPOSE, &[2])
            .commit(2);
        let s = t.apply(&b).unwrap();
        assert_eq!(s.disposes, 2, "dispose releases the whole subtree");
        assert_eq!(t.len(), 2);
        assert_eq!(t.check_invariants(), Ok(0));
        // Removing without disposing is detectable as a leak.
        t.apply(&B::default().op(OP_REMOVE_CHILD, &[1, 4]).commit(3))
            .unwrap();
        assert_eq!(t.check_invariants(), Ok(1));
    }

    #[test]
    fn props_set_and_remove() {
        let mut t = Tree::default();
        t.apply(&base().commit(1)).unwrap();
        let mut b = B::default().op(OP_SET_PROPS, &[2]);
        b.0.extend(2u16.to_le_bytes());
        b = b.str("testID").host(4).str("row");
        b = b.str("flex").host(3);
        b.0.extend(1.5f64.to_le_bytes());
        t.apply(&b.commit(2)).unwrap();
        assert_eq!(t.find_by_prop("testID", "row"), Some(2));
        let mut b = B::default().op(OP_SET_PROPS, &[2]);
        b.0.extend(1u16.to_le_bytes());
        t.apply(&b.str("testID").host(0).commit(3)).unwrap();
        assert_eq!(t.find_by_prop("testID", "row"), None);
        assert_eq!(
            t.node(2).unwrap().props.get("flex"),
            Some(&Prop::Number(1.5))
        );
    }
}
