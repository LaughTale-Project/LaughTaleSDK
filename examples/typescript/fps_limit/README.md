# FPS limit example

This TypeScript mod exposes the configurable FPS patch in the F10 debug window.
The target can be changed at runtime with the slider or directly through:

```ts
fps.set({ fps: 144 });
```

`fps.disable({})` restores the original game write.
