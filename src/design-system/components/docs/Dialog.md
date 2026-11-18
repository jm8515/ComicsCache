Modal for confirmations and short forms (rescan library, edit metadata, delete).
```jsx
<Dialog title="Rescan library?" onClose={close} actions={<><Button variant="outline" onClick={close}>Cancel</Button><Button>Rescan</Button></>}>
  ComicCollect will re-read every file in /comics. Reading progress is kept.
</Dialog>
```
- `inline` drops the overlay — use in docs only.
