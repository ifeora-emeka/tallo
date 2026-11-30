// POC E app: exercises the pass condition from docs/ROADMAP.md §3.2:
// counter (hooks + events), keyed list reorder, context theme switch, under StrictMode.
import { StrictMode, createContext, useContext, useMemo, useState } from "react";

// Stand-ins for @tallo/ui components; host types are internal strings.
const Box = (props) => <box {...props} />;
const Text = (props) => <text {...props} />;
const Button = ({ children, ...props }) => (
  <button accessibilityRole="button" {...props}>
    <Text>{children}</Text>
  </button>
);

const ThemeContext = createContext({ name: "light", color: "#111111" });

function ThemedLabel() {
  const theme = useContext(ThemeContext);
  return (
    <Text testID="themed" color={theme.color}>
      Theme: {theme.name}
    </Text>
  );
}

function Counter() {
  const [count, setCount] = useState(0);
  return (
    <Box testID="counter">
      <Text testID="count">Count: {count}</Text>
      <Button testID="increment" onPress={() => setCount((c) => c + 1)}>
        Increment
      </Button>
    </Box>
  );
}

function KeyedList({ rows }) {
  const [items, setItems] = useState(() =>
    Array.from({ length: rows }, (_, i) => ({ id: i, label: `Item ${i} · élément` })),
  );
  return (
    <Box testID="list">
      <Button testID="reverse" onPress={() => setItems((xs) => [...xs].reverse())}>
        Reverse
      </Button>
      <Button testID="remove-first" onPress={() => setItems((xs) => xs.slice(1))}>
        Remove first
      </Button>
      <Box testID="rows">
        {items.map((item) => (
          <Box key={item.id} testID={`row-${item.id}`}>
            <Text>{item.label}</Text>
          </Box>
        ))}
      </Box>
    </Box>
  );
}

export function App({ rows }) {
  const [dark, setDark] = useState(false);
  const theme = useMemo(
    () => (dark ? { name: "dark", color: "#eeeeee" } : { name: "light", color: "#111111" }),
    [dark],
  );
  return (
    <StrictMode>
      <ThemeContext.Provider value={theme}>
        <Box testID="app">
          <Button testID="toggle-theme" onPress={() => setDark((d) => !d)}>
            Toggle theme
          </Button>
          <ThemedLabel />
          <Counter />
          <KeyedList rows={rows} />
        </Box>
      </ThemeContext.Provider>
    </StrictMode>
  );
}
