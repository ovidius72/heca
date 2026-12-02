# Examples — how code is structured

> **⚠️ THESE ARE EXAMPLES.** They show the **shape** code takes: how a component, a list, a
> controller, an action, a test are put together. The names in them are **illustrative** — they are
> not references to existing code. For the real names, read the project's UI model and widget
> catalog. If an example names something the code does not have, do not invent it: use what exists
> and report the gap.

## Example 1 — a component: properties in, render out

```rust
pub struct PaneCard {
    pub name: TextValue,      // a fixed value or a live one
    pub active: BoolValue,
    pub open: Intent,         // what pressing it does: an action, by name
}

impl View for PaneCard {
    fn render(&self) -> impl Component {
        Row::new()
            .active(self.active.clone())
            .on_press(self.open.clone())
            .child(
                Grid::new()
                    .template_column("auto 1fr")             // parts → a grid with tracks
                    .child([Icon::new(Glyph::Terminal), Label::new("").text(self.name.clone())]),
            )
    }
}
```

## Example 2 — a list, and a part that comes and goes

```rust
impl View for SessionList {
    fn render(&self) -> impl Component {
        Flex::column()
            .gap(Spacing::S1)                                 // a theme step, not pixels
            .child(self.sessions.map(|s| SessionRow { name: s.name.clone().into() }))
    }
}

impl View for FolderLine {
    fn render(&self) -> impl Component {
        let path = self.path;                                 // handed on, not read here
        Label::new("").text(path).hidden(move || path.with(String::is_empty))
    }
}
```

## Example 3 — state of its own

```rust
impl View for RenameField {
    fn render(&self) -> impl Component {
        let text = signal(self.initial.clone());              // only this component needs it
        Input::new().value(text).on_submit(/* send self.submit with the text */)
    }
}
```

## Example 4 — the controller of a surface: the only reader of state

```rust
impl Provider for Sessions {                                  // what the host needs to place it
    fn id(&self) -> &str { "sessions" }
    fn title(&self) -> &str { "Sessions" }
    fn supported_regions(&self) -> RegionSet { RegionSet::sidebars() }
}

impl View for Sessions {                                      // what it shows
    fn render(&self) -> impl Component {
        SessionList { sessions: heca::store().sessions() }    // a live value, passed on
    }
}

// an extension's dock passes its own service's state the same way
impl View for RoomsDock {
    fn render(&self) -> impl Component {
        RoomList { rooms: self.shown.map(|v| &v.rooms) }
    }
}
```

## Example 5 — changing state: an action, declared once, sent by name

```rust
app.action("focus_session")
    .label("Go to session")
    .arg("key", ArgKind::Text, true, "The session to show")
    .policy(ActionPolicy::Global)
    .run(|store, args| { /* write the store; the store raises the event */ });

Row::new().on_press(Intent::new("focus_session").arg("key", PropValue::Text(key)));   // from a widget
heca::dispatch(Intent::new("focus_session").arg("key", PropValue::Text(key)));        // from code
```

## Example 6 — state outside the tree

```rust
let sessions = heca::store().sessions();
let how_many = sessions.with_untracked(Vec::len);             // the value now
on("session.changed", |ev| { /* hear the change */ });
```

## Example 7 — a widget's state belongs to its caller

```rust
let enabled = signal(true);                                   // the caller owns it
Toggle::new().on(enabled);                                    // the widget follows it and,
                                                              // when clicked, writes it back
```

## Example 8 — testing a component with plain values

```rust
let list = SessionList { sessions: signal(vec![Session::new("work"), Session::new("tests")]) };
// lay it out, paint it into a scene, assert what is drawn — or click and assert the action sent
```

## Example 9 — wrong → right

```rust
// ✗ a component reads state                       ✓ the controller passes a value
Label::new(store.title())                           Label::new("").text(self.title.clone())

// ✗ a live value read while building               ✓ handed to a builder
if self.open.get() { panel } else { … }             panel.hidden(move || !open.get())

// ✗ writing into a widget from outside             ✓ a value it was given once
row.state().set(true)                               Row::new().active(move || cursor.get() == key)

// ✗ a change reported with a type tag              ✓ the caller's value, written back
.on_change(|a| if let SignalData::Bool(b) = a.data { … })      Toggle::new().on(enabled)

// ✗ pixels by hand                                 ✓ shares and theme steps
.width(region_w - gap * 2.0)                        .flex(1.0).padding(Spacing::S2)

// ✗ a child by position                            ✓ named parts
children[0]                                         Grid::new().template_area(["head", "body"])

// ✗ checking a value every frame                   ✓ the value notifies its followers
fn advance(..) { if label != seen { … } }           Label::new("").text(signal)
```
