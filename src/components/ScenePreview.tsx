// Live <canvas> preview for a procedural scene, driven by SubAgent 4's scene
// engine (`createSceneEngine`). Loads the scene, plays it, keeps it resized to
// the element and disposes the engine on unmount.

import { useEffect, useRef } from "react";
import type { Scene, SceneEngine } from "../types/scene";
import { createSceneEngine } from "../scenes";

export default function ScenePreview({
  scene,
  className = "",
}: {
  scene: Scene;
  className?: string;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const engineRef = useRef<SceneEngine | null>(null);
  const sceneRef = useRef(scene);
  sceneRef.current = scene;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const engine = createSceneEngine(canvas);
    engineRef.current = engine;
    engine.load(sceneRef.current);
    engine.play();

    const resize = () => {
      const rect = canvas.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        // Pass CSS pixels: the engine's renderer already applies its own
        // devicePixelRatio when sizing the drawing buffer.
        engine.resize(rect.width, rect.height);
      }
    };
    resize();

    const observer = new ResizeObserver(resize);
    observer.observe(canvas);

    return () => {
      observer.disconnect();
      engine.dispose();
      engineRef.current = null;
    };
  }, []);

  // Reload the scene whenever it changes (e.g. preset switch).
  useEffect(() => {
    engineRef.current?.load(scene);
  }, [scene]);

  return <canvas ref={canvasRef} className={`block h-full w-full ${className}`} />;
}
