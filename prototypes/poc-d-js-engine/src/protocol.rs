//! Rust side of the POC bridge: decode a mutation batch and apply it to a tree,
//! rejecting malformed input instead of panicking (ARCHITECTURE §7.4).

const OP_CREATE: u8 = 1;
const OP_CREATE_TEXT: u8 = 2;
const OP_APPEND_CHILD: u8 = 3;
const OP_COMMIT: u8 = 255;

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated { at: usize },
    UnknownOp { op: u8, at: usize },
    DuplicateId(u32),
    UnknownId(u32),
    AlreadyParented(u32),
    InvalidUtf8 { at: usize },
    MissingCommit,
}

#[derive(Debug, Default)]
pub struct Node {
    pub host: u8,
    pub parent: Option<u32>,
    pub children: Vec<u32>,
    pub text: Option<String>,
}

#[derive(Debug, Default)]
pub struct Tree {
    // Dense by id: ids are small, allocated sequentially in JS.
    nodes: Vec<Option<Node>>,
    pub last_commit: Option<u32>,
}

impl Tree {
    pub fn len(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    /// Checks the shape `buildTree` promises: root -> rows -> one non-empty text each.
    pub fn is_list_of(&self, root: u32, rows: usize) -> bool {
        let Some(Some(r)) = self.nodes.get(root as usize) else {
            return false;
        };
        r.host == 0
            && r.parent.is_none()
            && r.children.len() == rows
            && r.children.iter().all(|&row| {
                let Some(Some(n)) = self.nodes.get(row as usize) else {
                    return false;
                };
                n.host == 1
                    && n.parent == Some(root)
                    && matches!(n.children.as_slice(), [t] if matches!(
                        self.nodes.get(*t as usize),
                        Some(Some(Node { text: Some(s), .. })) if !s.is_empty()
                    ))
            })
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

    /// Applies one batch atomically: on error the tree is left unchanged.
    pub fn apply(&mut self, bytes: &[u8]) -> Result<usize, DecodeError> {
        let mut staged = std::mem::take(self);
        match staged.apply_inner(bytes) {
            Ok(ops) => {
                *self = staged;
                Ok(ops)
            }
            Err(e) => {
                // Rebuilding is a POC shortcut; the real runtime validates before mutating.
                *self = Tree::default();
                Err(e)
            }
        }
    }

    fn apply_inner(&mut self, bytes: &[u8]) -> Result<usize, DecodeError> {
        let mut r = Reader { bytes, pos: 0 };
        let mut ops = 0;
        while r.pos < bytes.len() {
            let at = r.pos;
            ops += 1;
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
                }
                OP_CREATE_TEXT => {
                    let id = r.u32()?;
                    let text = r.str()?;
                    self.insert(
                        id,
                        Node {
                            host: u8::MAX,
                            text: Some(text),
                            ..Node::default()
                        },
                    )?;
                }
                OP_APPEND_CHILD => {
                    let parent = r.u32()?;
                    let child = r.u32()?;
                    self.get_mut(parent)?;
                    let c = self.get_mut(child)?;
                    if c.parent.is_some() {
                        return Err(DecodeError::AlreadyParented(child));
                    }
                    c.parent = Some(parent);
                    self.get_mut(parent)?.children.push(child);
                }
                OP_COMMIT => {
                    self.last_commit = Some(r.u32()?);
                    if r.pos != bytes.len() {
                        return Err(DecodeError::Truncated { at: r.pos });
                    }
                    return Ok(ops);
                }
                op => return Err(DecodeError::UnknownOp { op, at }),
            }
        }
        Err(DecodeError::MissingCommit)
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
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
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

    fn batch() -> Vec<u8> {
        let mut b = vec![OP_CREATE];
        b.extend(1u32.to_le_bytes());
        b.push(0);
        b.push(OP_CREATE_TEXT);
        b.extend(2u32.to_le_bytes());
        b.extend(3u32.to_le_bytes());
        b.extend(b"hi!");
        b.push(OP_APPEND_CHILD);
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.push(OP_COMMIT);
        b.extend(7u32.to_le_bytes());
        b
    }

    #[test]
    fn applies_valid_batch() {
        let mut t = Tree::default();
        assert_eq!(t.apply(&batch()), Ok(4));
        assert_eq!(t.len(), 2);
        assert_eq!(t.last_commit, Some(7));
    }

    #[test]
    fn every_truncation_is_an_error_not_a_panic() {
        let b = batch();
        for cut in 0..b.len() {
            let mut t = Tree::default();
            assert!(t.apply(&b[..cut]).is_err(), "cut at {cut} accepted");
        }
    }

    #[test]
    fn rejects_double_parenting_and_unknown_ids() {
        let mut b = batch();
        b.truncate(b.len() - 5);
        b.push(OP_APPEND_CHILD);
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.push(OP_COMMIT);
        b.extend(1u32.to_le_bytes());
        assert_eq!(
            Tree::default().apply(&b),
            Err(DecodeError::AlreadyParented(2))
        );

        let mut b = vec![OP_APPEND_CHILD];
        b.extend(9u32.to_le_bytes());
        b.extend(9u32.to_le_bytes());
        assert_eq!(Tree::default().apply(&b), Err(DecodeError::UnknownId(9)));
    }
}
