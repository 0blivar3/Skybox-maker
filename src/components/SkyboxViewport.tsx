import { useEffect, useRef } from "react";
import * as THREE from "three";

type Props = { imageUrl: string | null; mode: "panorama" | "preview" };

export default function SkyboxViewport({ imageUrl, mode }: Props) {
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    const scene = new THREE.Scene();
    scene.background = new THREE.Color("#11151b");
    const camera = new THREE.PerspectiveCamera(72, 1, 0.1, 100);
    camera.position.set(0, 0, 0.01);
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: false });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    element.appendChild(renderer.domElement);

    const geometry = new THREE.SphereGeometry(20, 64, 40);
    geometry.scale(-1, 1, 1);
    const material = new THREE.MeshBasicMaterial({ color: imageUrl ? 0xffffff : 0x293746, side: THREE.BackSide });
    const sphere = new THREE.Mesh(geometry, material);
    scene.add(sphere);

    let texture: THREE.Texture | undefined;
    let dragging = false;
    let previousX = 0;
    let previousY = 0;
    let longitude = 0;
    let latitude = 0;
    const resize = () => {
      const width = Math.max(element.clientWidth, 1);
      const height = Math.max(element.clientHeight, 1);
      camera.aspect = width / height;
      camera.updateProjectionMatrix();
      renderer.setSize(width, height);
    };
    const onDown = (event: PointerEvent) => { dragging = true; previousX = event.clientX; previousY = event.clientY; renderer.domElement.setPointerCapture(event.pointerId); };
    const onMove = (event: PointerEvent) => {
      if (!dragging) return;
      longitude -= (event.clientX - previousX) * 0.18;
      latitude = THREE.MathUtils.clamp(latitude + (event.clientY - previousY) * 0.18, -85, 85);
      previousX = event.clientX; previousY = event.clientY;
    };
    const onUp = () => { dragging = false; };
    const onWheel = (event: WheelEvent) => {
      camera.fov = THREE.MathUtils.clamp(camera.fov + event.deltaY * 0.025, 35, 100);
      camera.updateProjectionMatrix();
    };
    renderer.domElement.addEventListener("pointerdown", onDown);
    renderer.domElement.addEventListener("pointermove", onMove);
    renderer.domElement.addEventListener("pointerup", onUp);
    renderer.domElement.addEventListener("pointercancel", onUp);
    renderer.domElement.addEventListener("wheel", onWheel, { passive: true });
    const observer = new ResizeObserver(resize);
    observer.observe(element);
    resize();

    if (imageUrl) {
      new THREE.TextureLoader().load(imageUrl, loaded => {
        texture = loaded;
        texture.colorSpace = THREE.SRGBColorSpace;
        material.map = texture;
        material.needsUpdate = true;
      }, undefined, () => { scene.background = new THREE.Color("#482b31"); });
    }

    let frame = 0;
    const render = () => {
      frame = requestAnimationFrame(render);
      const phi = THREE.MathUtils.degToRad(90 - latitude);
      const theta = THREE.MathUtils.degToRad(longitude);
      camera.lookAt(
        Math.sin(phi) * Math.sin(theta),
        Math.cos(phi),
        Math.sin(phi) * Math.cos(theta)
      );
      renderer.render(scene, camera);
    };
    render();

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onDown);
      renderer.domElement.removeEventListener("pointermove", onMove);
      renderer.domElement.removeEventListener("pointerup", onUp);
      renderer.domElement.removeEventListener("pointercancel", onUp);
      renderer.domElement.removeEventListener("wheel", onWheel);
      texture?.dispose(); geometry.dispose(); material.dispose(); renderer.dispose();
      element.removeChild(renderer.domElement);
    };
  }, [imageUrl, mode]);

  return <div className="viewport-canvas" ref={host} aria-label="Interactive 360 degree panorama preview" />;
}