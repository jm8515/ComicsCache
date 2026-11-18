Section switcher. `folder` = longbox divider tabs for page-level filters; `pills` = compact segmented control.
```jsx
<Tabs items={[{id:'all',label:'All',count:1204},{id:'reading',label:'Reading',count:7}]} value={tab} onChange={setTab} />
<Tabs variant="pills" items={[{id:'1',label:'Single'},{id:'2',label:'Spread'}]} value={mode} onChange={setMode} />
```
