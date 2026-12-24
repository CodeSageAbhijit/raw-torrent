import React, { useMemo, useRef } from 'react';
import { Canvas, useFrame } from '@react-three/fiber';
import { Float, Html, OrbitControls, RoundedBox, Sparkles } from '@react-three/drei';
import * as THREE from 'three';

/**
 * Generates a crisp procedural CanvasTexture for each 3D device screen so the
 * MacBook, Android Phone, and Windows Monitor display authentic RawTorrent UI!
 */
function makeScreenTexture(variant) {
  const c = document.createElement('canvas');
  c.width = variant === 'phone' ? 280 : 512;
  c.height = variant === 'phone' ? 560 : 320;
  const ctx = c.getContext('2d');

  // Deep Apple obsidian background
  const bg = ctx.createLinearGradient(0, 0, c.width, c.height);
  bg.addColorStop(0, '#14141C');
  bg.addColorStop(1, '#060609');
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, c.width, c.height);

  // Subtle crimson/cobalt ambient glow
  const glow = ctx.createRadialGradient(
    c.width * 0.25,
    c.height * 0.2,
    10,
    c.width * 0.25,
    c.height * 0.2,
    c.width * 0.65
  );
  const accent =
    variant === 'phone' ? '#30D158' : variant === 'windows' ? '#0A84FF' : '#FA243C';
  glow.addColorStop(0, `${accent}44`);
  glow.addColorStop(1, 'transparent');
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, c.width, c.height);

  const w = c.width;
  const h = c.height;

  // Header
  ctx.fillStyle = '#FFFFFF';
  ctx.font = variant === 'phone' ? '800 22px sans-serif' : '800 24px sans-serif';
  ctx.fillText('RawTorrent', 24, variant === 'phone' ? 56 : 44);

  // Accent badge
  ctx.fillStyle = accent;
  ctx.beginPath();
  ctx.roundRect(24, variant === 'phone' ? 76 : 62, 118, 24, 12);
  ctx.fill();
  ctx.fillStyle = variant === 'phone' ? '#050507' : '#FFFFFF';
  ctx.font = '800 11px sans-serif';
  ctx.fillText(
    variant === 'phone' ? 'RUST JNI • LIVE' : variant === 'windows' ? 'GPUI • WIN x64' : 'GPUI • METAL',
    36,
    variant === 'phone' ? 92 : 78
  );

  // Speed hero block
  ctx.fillStyle = 'rgba(255,255,255,0.06)';
  ctx.beginPath();
  ctx.roundRect(24, variant === 'phone' ? 124 : 108, w - 48, variant === 'phone' ? 116 : 96, 18);
  ctx.fill();
  ctx.fillStyle = '#FFFFFF';
  ctx.font = variant === 'phone' ? '800 32px sans-serif' : '800 38px sans-serif';
  ctx.fillText(
    variant === 'phone' ? '30.8 MB' : variant === 'windows' ? '21 MB' : '79 MB',
    40,
    variant === 'phone' ? 178 : 158
  );
  ctx.fillStyle = 'rgba(255,255,255,0.6)';
  ctx.font = '600 13px sans-serif';
  ctx.fillText(
    variant === 'phone'
      ? 'APK • Zero FUSE slowdown'
      : variant === 'windows'
      ? 'Native x64 • Zero Chromium'
      : 'RAM Footprint • 5–7× lighter',
    40,
    variant === 'phone' ? 208 : 184
  );

  // Piece map grid
  const cols = variant === 'phone' ? 10 : 18;
  const rows = variant === 'phone' ? 10 : 4;
  const gx = 24;
  const gy = variant === 'phone' ? 276 : 226;
  const cell = Math.floor((w - 48 - (cols - 1) * 4) / cols);
  for (let r = 0; r < rows; r++) {
    for (let col = 0; col < cols; col++) {
      const idx = r * cols + col;
      const hash = ((idx * 37 + (variant === 'phone' ? 11 : 7)) % 10);
      ctx.fillStyle =
        hash < 6 ? '#30D158' : hash < 8 ? '#FF9F0A' : 'rgba(255,255,255,0.12)';
      ctx.beginPath();
      ctx.roundRect(gx + col * (cell + 4), gy + r * (cell + 4), cell, cell, 4);
      ctx.fill();
    }
  }

  // Bottom bar
  ctx.fillStyle = 'rgba(255,255,255,0.18)';
  ctx.beginPath();
  ctx.roundRect(24, h - 38, w - 48, 8, 4);
  ctx.fill();
  ctx.fillStyle = accent;
  ctx.beginPath();
  ctx.roundRect(24, h - 38, (w - 48) * 0.78, 8, 4);
  ctx.fill();

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

function PacketStream({ start, end, color, speed = 0.65, offset = 0 }) {
  const meshRef = useRef();
  const curve = useMemo(() => {
    const mid = start.clone().lerp(end, 0.5);
    mid.y += 0.65;
    return new THREE.QuadraticBezierCurve3(start, mid, end);
  }, [start, end]);

  const lineGeom = useMemo(() => {
    const pts = curve.getPoints(32);
    return new THREE.BufferGeometry().setFromPoints(pts);
  }, [curve]);

  useFrame(({ clock }) => {
    if (!meshRef.current) return;
    const t = (clock.getElapsedTime() * speed + offset) % 1;
    const pos = curve.getPointAt(t);
    meshRef.current.position.copy(pos);
    const pulse = 0.85 + Math.sin(clock.getElapsedTime() * 6 + offset * 10) * 0.25;
    meshRef.current.scale.setScalar(pulse);
  });

  return (
    <group>
      <line geometry={lineGeom}>
        <lineBasicMaterial color={color} transparent opacity={0.28} />
      </line>
      <mesh ref={meshRef}>
        <sphereGeometry args={[0.075, 16, 16]} />
        <meshStandardMaterial color={color} emissive={color} emissiveIntensity={2.6} />
      </mesh>
    </group>
  );
}

function SwarmCore() {
  const coreRef = useRef();
  const ringRef = useRef();
  const ring2Ref = useRef();

  useFrame(({ clock }) => {
    const t = clock.getElapsedTime();
    if (coreRef.current) {
      coreRef.current.rotation.y = t * 0.45;
      coreRef.current.rotation.x = t * 0.22;
    }
    if (ringRef.current) ringRef.current.rotation.z = t * 0.35;
    if (ring2Ref.current) ring2Ref.current.rotation.y = -t * 0.4;
  });

  return (
    <group position={[0, 0.15, 0]}>
      <mesh ref={coreRef}>
        <icosahedronGeometry args={[0.62, 1]} />
        <meshStandardMaterial
          color="#FA243C"
          emissive="#FA243C"
          emissiveIntensity={1.1}
          roughness={0.2}
          metalness={0.65}
          wireframe
        />
      </mesh>
      <mesh>
        <sphereGeometry args={[0.38, 24, 24]} />
        <meshStandardMaterial
          color="#16161F"
          emissive="#FA243C"
          emissiveIntensity={0.75}
          roughness={0.18}
          metalness={0.85}
        />
      </mesh>
      <mesh ref={ringRef} rotation={[Math.PI / 2.2, 0.3, 0]}>
        <torusGeometry args={[1.05, 0.014, 16, 80]} />
        <meshStandardMaterial color="#FA243C" emissive="#FA243C" emissiveIntensity={1.5} />
      </mesh>
      <mesh ref={ring2Ref} rotation={[0.45, Math.PI / 3, 0]}>
        <torusGeometry args={[1.32, 0.01, 16, 80]} />
        <meshStandardMaterial color="#0A84FF" emissive="#0A84FF" emissiveIntensity={1.2} />
      </mesh>
      <Html position={[0, -0.95, 0]} center distanceFactor={9} style={{ pointerEvents: 'none' }}>
        <div className="px-2.5 py-0.5 rounded-full bg-black/70 border border-crimson/50 text-[10px] font-bold tracking-widest text-white whitespace-nowrap">
          RUST CORE
        </div>
      </Html>
    </group>
  );
}

function LaptopModel({ position, rotation, active, onSelect }) {
  const screenTex = useMemo(() => makeScreenTexture('macos'), []);
  return (
    <Float speed={1.8} rotationIntensity={0.15} floatIntensity={0.35}>
      <group
        position={position}
        rotation={rotation}
        scale={active ? 1.16 : 0.96}
        onClick={(e) => {
          e.stopPropagation();
          onSelect?.('macos');
        }}
      >
        {/* Base / keyboard deck */}
        <RoundedBox args={[2.1, 0.09, 1.4]} radius={0.04} smoothness={4} position={[0, -0.58, 0.25]}>
          <meshStandardMaterial color="#1F1F28" metalness={0.82} roughness={0.28} />
        </RoundedBox>
        {/* Keyboard subtle strip */}
        <mesh position={[0, -0.525, 0.14]} rotation={[-Math.PI / 2, 0, 0]}>
          <planeGeometry args={[1.72, 0.72]} />
          <meshStandardMaterial color="#0B0B10" roughness={0.55} />
        </mesh>
        {/* Lid */}
        <group position={[0, -0.52, -0.4]} rotation={[-0.22, 0, 0]}>
          <RoundedBox args={[2.06, 1.32, 0.07]} radius={0.04} smoothness={4} position={[0, 0.66, 0]}>
            <meshStandardMaterial
              color={active ? '#2B2B38' : '#1E1E26'}
              metalness={0.84}
              roughness={0.22}
            />
          </RoundedBox>
          {/* Glowing screen */}
          <mesh position={[0, 0.66, 0.042]}>
            <planeGeometry args={[1.88, 1.16]} />
            <meshBasicMaterial map={screenTex} />
          </mesh>
          {/* Active halo */}
          {active && (
            <pointLight position={[0, 0.7, 0.8]} intensity={1.8} distance={4} color="#FA243C" />
          )}
        </group>
        <Html position={[0, -0.95, 0.2]} center distanceFactor={9} style={{ pointerEvents: 'none' }}>
          <div
            className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold tracking-wider whitespace-nowrap border ${
              active
                ? 'bg-crimson/90 border-white/40 text-white'
                : 'bg-black/60 border-white/15 text-white/75'
            }`}
          >
            macOS · 21 MB
          </div>
        </Html>
      </group>
    </Float>
  );
}

function PhoneModel({ position, rotation, active, onSelect }) {
  const screenTex = useMemo(() => makeScreenTexture('phone'), []);
  return (
    <Float speed={2.2} rotationIntensity={0.2} floatIntensity={0.45}>
      <group
        position={position}
        rotation={rotation}
        scale={active ? 1.18 : 0.98}
        onClick={(e) => {
          e.stopPropagation();
          onSelect?.('android');
        }}
      >
        <RoundedBox args={[0.92, 1.88, 0.1]} radius={0.12} smoothness={5}>
          <meshStandardMaterial
            color={active ? '#282834' : '#1B1B24'}
            metalness={0.85}
            roughness={0.2}
          />
        </RoundedBox>
        <mesh position={[0, 0, 0.056]}>
          <planeGeometry args={[0.8, 1.72]} />
          <meshBasicMaterial map={screenTex} />
        </mesh>
        {/* Dynamic pill notch */}
        <RoundedBox args={[0.24, 0.055, 0.02]} radius={0.025} position={[0, 0.76, 0.06]}>
          <meshStandardMaterial color="#050507" roughness={0.2} />
        </RoundedBox>
        {active && (
          <pointLight position={[0, 0.1, 0.9]} intensity={1.7} distance={4} color="#30D158" />
        )}
        <Html position={[0, -1.25, 0]} center distanceFactor={9} style={{ pointerEvents: 'none' }}>
          <div
            className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold tracking-wider whitespace-nowrap border ${
              active
                ? 'bg-mint text-black border-white/50'
                : 'bg-black/60 border-white/15 text-white/75'
            }`}
          >
            Android · 30.8 MB
          </div>
        </Html>
      </group>
    </Float>
  );
}

function DesktopModel({ position, rotation, active, onSelect }) {
  const screenTex = useMemo(() => makeScreenTexture('windows'), []);
  return (
    <Float speed={1.6} rotationIntensity={0.12} floatIntensity={0.32}>
      <group
        position={position}
        rotation={rotation}
        scale={active ? 1.15 : 0.95}
        onClick={(e) => {
          e.stopPropagation();
          onSelect?.('windows');
        }}
      >
        {/* Monitor bezel */}
        <RoundedBox args={[2.16, 1.32, 0.1]} radius={0.05} smoothness={4} position={[0, 0.25, 0]}>
          <meshStandardMaterial
            color={active ? '#242A38' : '#1B1D26'}
            metalness={0.82}
            roughness={0.24}
          />
        </RoundedBox>
        <mesh position={[0, 0.25, 0.056]}>
          <planeGeometry args={[1.98, 1.14]} />
          <meshBasicMaterial map={screenTex} />
        </mesh>
        {/* Stand neck */}
        <RoundedBox args={[0.22, 0.56, 0.08]} radius={0.03} position={[0, -0.58, -0.04]}>
          <meshStandardMaterial color="#20202A" metalness={0.8} roughness={0.3} />
        </RoundedBox>
        {/* Stand base */}
        <RoundedBox args={[0.92, 0.06, 0.56]} radius={0.03} position={[0, -0.88, 0.08]}>
          <meshStandardMaterial color="#20202A" metalness={0.8} roughness={0.3} />
        </RoundedBox>
        {active && (
          <pointLight position={[0, 0.25, 0.9]} intensity={1.8} distance={4} color="#0A84FF" />
        )}
        <Html position={[0, -1.2, 0.08]} center distanceFactor={9} style={{ pointerEvents: 'none' }}>
          <div
            className={`px-2.5 py-0.5 rounded-full text-[10px] font-bold tracking-wider whitespace-nowrap border ${
              active
                ? 'bg-cobalt border-white/40 text-white'
                : 'bg-black/60 border-white/15 text-white/75'
            }`}
          >
            Windows · x64
          </div>
        </Html>
      </group>
    </Float>
  );
}

function Scene({ activePlatform, onSelect }) {
  const corePos = useMemo(() => new THREE.Vector3(0, 0.15, 0), []);
  const phonePos = useMemo(() => new THREE.Vector3(-2.85, 0.1, 0.55), []);
  const macPos = useMemo(() => new THREE.Vector3(0.0, 0.1, 2.35), []);
  const winPos = useMemo(() => new THREE.Vector3(2.85, 0.1, 0.4), []);

  return (
    <>
      <color attach="background" args={['#050507']} />
      <ambientLight intensity={0.75} />
      <directionalLight position={[5, 7, 5]} intensity={1.8} color="#FFFFFF" />
      <directionalLight position={[-5, 2, -4]} intensity={0.9} color="#FA243C" />
      <directionalLight position={[5, -2, 3]} intensity={0.65} color="#0A84FF" />

      <Sparkles count={75} scale={9} size={1.6} speed={0.28} color="#FFFFFF" opacity={0.35} />

      <SwarmCore />

      <PhoneModel
        position={[-2.85, 0.1, 0.55]}
        rotation={[0, 0.42, 0]}
        active={activePlatform === 'android'}
        onSelect={onSelect}
      />
      <LaptopModel
        position={[0.0, -0.02, 2.35]}
        rotation={[0.06, 0, 0]}
        active={activePlatform === 'macos'}
        onSelect={onSelect}
      />
      <DesktopModel
        position={[2.85, 0.12, 0.4]}
        rotation={[0, -0.45, 0]}
        active={activePlatform === 'windows'}
        onSelect={onSelect}
      />

      {/* Live bidirectional packet streams connecting all 3 platforms via rust_core */}
      <PacketStream start={corePos} end={phonePos} color="#30D158" speed={0.62} offset={0.0} />
      <PacketStream start={phonePos} end={corePos} color="#FF9F0A" speed={0.48} offset={0.3} />
      <PacketStream start={corePos} end={macPos} color="#FA243C" speed={0.72} offset={0.15} />
      <PacketStream start={macPos} end={corePos} color="#BF5AF2" speed={0.55} offset={0.55} />
      <PacketStream start={corePos} end={winPos} color="#0A84FF" speed={0.68} offset={0.25} />
      <PacketStream start={winPos} end={corePos} color="#40C8E0" speed={0.5} offset={0.7} />

      <OrbitControls
        enablePan={false}
        enableZoom={false}
        autoRotate
        autoRotateSpeed={0.55}
        minPolarAngle={Math.PI / 3.2}
        maxPolarAngle={Math.PI / 1.9}
      />
    </>
  );
}

class SceneErrorBoundary extends React.Component {
  constructor(props) {
    super(props);
    this.state = { hasError: false };
  }
  static getDerivedStateFromError() {
    return { hasError: true };
  }
  render() {
    if (this.state.hasError) {
      return (
        <div className="w-full h-full flex items-center justify-center bg-surface/60 rounded-3xl border border-white/10">
          <img src="/logo.png" alt="RawTorrent" className="w-24 h-24 rounded-3xl opacity-90" />
        </div>
      );
    }
    return this.props.children;
  }
}

export default function SwarmHero3D({ activePlatform, onSelect }) {
  return (
    <SceneErrorBoundary>
      <div className="w-full h-full cursor-grab active:cursor-grabbing">
        <Canvas
          camera={{ position: [0, 1.35, 7.1], fov: 40 }}
          dpr={[1, 2]}
          gl={{ antialias: true, powerPreference: 'high-performance' }}
        >
          <Scene activePlatform={activePlatform} onSelect={onSelect} />
        </Canvas>
      </div>
    </SceneErrorBoundary>
  );
}
