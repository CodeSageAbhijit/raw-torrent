import 'dart:math' as math;
import 'dart:ui';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_theme.dart';

/// Clean SF-Symbol-proportioned minimal vector icons drawn directly on Canvas.
enum AMIcon {
  home,
  queue,
  live,
  settings,
  play,
  pause,
  more,
  plus,
  search,
  close,
  chevronRight,
  chevronDown,
  download,
  share,
  trash,
  check,
  sun,
  moon,
  wifi,
  battery,
  cool,
  bolt,
  link,
  file,
  eye,
  people,
  grid,
  wave,
}

class AMGlyph extends StatelessWidget {
  final AMIcon icon;
  final double size;
  final Color color;
  final bool filled;
  final double strokeWidth;

  const AMGlyph(
    this.icon, {
    super.key,
    this.size = 22,
    required this.color,
    this.filled = false,
    this.strokeWidth = 2.0,
  });

  @override
  Widget build(BuildContext context) {
    return CustomPaint(size: Size.square(size), painter: _AMGlyphPainter(icon, color, filled, strokeWidth));
  }
}

class _AMGlyphPainter extends CustomPainter {
  final AMIcon icon;
  final Color color;
  final bool filled;
  final double sw;
  _AMGlyphPainter(this.icon, this.color, this.filled, this.sw);

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final h = size.height;
    final s = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = sw
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final f = Paint()..color = color;

    switch (icon) {
      case AMIcon.home:
        final house = Path()
          ..moveTo(w * 0.14, h * 0.48)
          ..lineTo(w * 0.5, h * 0.16)
          ..lineTo(w * 0.86, h * 0.48)
          ..lineTo(w * 0.86, h * 0.86)
          ..lineTo(w * 0.58, h * 0.86)
          ..lineTo(w * 0.58, h * 0.62)
          ..lineTo(w * 0.42, h * 0.62)
          ..lineTo(w * 0.42, h * 0.86)
          ..lineTo(w * 0.14, h * 0.86)
          ..close();
        canvas.drawPath(house, filled ? f : s);
      case AMIcon.queue:
        for (final y in const [0.26, 0.5, 0.74]) {
          canvas.drawLine(Offset(w * 0.16, h * y), Offset(w * 0.84, h * y), s);
        }
        canvas.drawCircle(Offset(w * 0.16, h * 0.26), sw * 0.45, f);
      case AMIcon.live:
        final c = Offset(w * 0.5, h * 0.5);
        canvas.drawCircle(c, w * 0.10, f);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.26), -0.8, 1.6, false, s);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.26), math.pi - 0.8, 1.6, false, s);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.42), -0.85, 1.7, false, s);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.42), math.pi - 0.85, 1.7, false, s);
      case AMIcon.settings:
        final c = Offset(w * 0.5, h * 0.5);
        canvas.drawCircle(c, w * 0.28, s);
        canvas.drawCircle(c, w * 0.11, filled ? f : s);
        for (var i = 0; i < 8; i++) {
          final a = i * math.pi / 4;
          canvas.drawLine(
            Offset(c.dx + math.cos(a) * w * 0.30, c.dy + math.sin(a) * w * 0.30),
            Offset(c.dx + math.cos(a) * w * 0.42, c.dy + math.sin(a) * w * 0.42),
            s,
          );
        }
      case AMIcon.play:
        final p = Path()
          ..moveTo(w * 0.28, h * 0.18)
          ..lineTo(w * 0.82, h * 0.50)
          ..lineTo(w * 0.28, h * 0.82)
          ..close();
        canvas.drawPath(p, f);
      case AMIcon.pause:
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.24, h * 0.18, w * 0.19, h * 0.64), Radius.circular(w * 0.06)), f);
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.57, h * 0.18, w * 0.19, h * 0.64), Radius.circular(w * 0.06)), f);
      case AMIcon.more:
        for (final x in const [0.22, 0.50, 0.78]) {
          canvas.drawCircle(Offset(w * x, h * 0.5), w * 0.085, f);
        }
      case AMIcon.plus:
        canvas.drawLine(Offset(w * 0.5, h * 0.18), Offset(w * 0.5, h * 0.82), s);
        canvas.drawLine(Offset(w * 0.18, h * 0.5), Offset(w * 0.82, h * 0.5), s);
      case AMIcon.search:
        canvas.drawCircle(Offset(w * 0.44, h * 0.44), w * 0.26, s);
        canvas.drawLine(Offset(w * 0.64, h * 0.64), Offset(w * 0.86, h * 0.86), s);
      case AMIcon.close:
        canvas.drawLine(Offset(w * 0.24, h * 0.24), Offset(w * 0.76, h * 0.76), s);
        canvas.drawLine(Offset(w * 0.76, h * 0.24), Offset(w * 0.24, h * 0.76), s);
      case AMIcon.chevronRight:
        canvas.drawPath(Path()..moveTo(w * 0.36, h * 0.22)..lineTo(w * 0.66, h * 0.50)..lineTo(w * 0.36, h * 0.78), s);
      case AMIcon.chevronDown:
        canvas.drawPath(Path()..moveTo(w * 0.22, h * 0.38)..lineTo(w * 0.50, h * 0.68)..lineTo(w * 0.78, h * 0.38), s);
      case AMIcon.download:
        canvas.drawLine(Offset(w * 0.5, h * 0.18), Offset(w * 0.5, h * 0.64), s);
        canvas.drawPath(Path()..moveTo(w * 0.30, h * 0.46)..lineTo(w * 0.5, h * 0.66)..lineTo(w * 0.70, h * 0.46), s);
        canvas.drawPath(Path()..moveTo(w * 0.18, h * 0.74)..lineTo(w * 0.18, h * 0.85)..lineTo(w * 0.82, h * 0.85)..lineTo(w * 0.82, h * 0.74), s);
      case AMIcon.share:
        canvas.drawLine(Offset(w * 0.5, h * 0.62), Offset(w * 0.5, h * 0.18), s);
        canvas.drawPath(Path()..moveTo(w * 0.32, h * 0.36)..lineTo(w * 0.5, h * 0.18)..lineTo(w * 0.68, h * 0.36), s);
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.2, h * 0.44, w * 0.6, h * 0.42), Radius.circular(w * 0.1)), s);
      case AMIcon.trash:
        canvas.drawLine(Offset(w * 0.2, h * 0.28), Offset(w * 0.8, h * 0.28), s);
        canvas.drawLine(Offset(w * 0.38, h * 0.18), Offset(w * 0.62, h * 0.18), s);
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.28, h * 0.28, w * 0.44, h * 0.56), Radius.circular(w * 0.08)), s);
      case AMIcon.check:
        canvas.drawPath(Path()..moveTo(w * 0.2, h * 0.52)..lineTo(w * 0.42, h * 0.74)..lineTo(w * 0.8, h * 0.28), s);
      case AMIcon.sun:
        final c = Offset(w * 0.5, h * 0.5);
        canvas.drawCircle(c, w * 0.20, f);
        for (var i = 0; i < 8; i++) {
          final a = i * math.pi / 4;
          canvas.drawLine(
            Offset(c.dx + math.cos(a) * w * 0.30, c.dy + math.sin(a) * w * 0.30),
            Offset(c.dx + math.cos(a) * w * 0.42, c.dy + math.sin(a) * w * 0.42),
            s,
          );
        }
      case AMIcon.moon:
        final outer = Path()..addOval(Rect.fromCircle(center: Offset(w * 0.5, h * 0.5), radius: w * 0.34));
        final cut = Path()..addOval(Rect.fromCircle(center: Offset(w * 0.64, h * 0.38), radius: w * 0.28));
        canvas.drawPath(Path.combine(PathOperation.difference, outer, cut), f);
      case AMIcon.wifi:
        final c = Offset(w * 0.5, h * 0.76);
        canvas.drawCircle(c, w * 0.07, f);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.24), -math.pi * 0.78, math.pi * 0.56, false, s);
        canvas.drawArc(Rect.fromCircle(center: c, radius: w * 0.42), -math.pi * 0.78, math.pi * 0.56, false, s);
      case AMIcon.battery:
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.12, h * 0.28, w * 0.68, h * 0.44), Radius.circular(w * 0.10)), s);
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.20, h * 0.36, w * 0.42, h * 0.28), Radius.circular(w * 0.05)), f);
        canvas.drawRect(Rect.fromLTWH(w * 0.84, h * 0.40, w * 0.06, h * 0.20), f);
      case AMIcon.cool:
        canvas.drawLine(Offset(w * 0.5, h * 0.14), Offset(w * 0.5, h * 0.86), s);
        canvas.drawLine(Offset(w * 0.18, h * 0.32), Offset(w * 0.82, h * 0.68), s);
        canvas.drawLine(Offset(w * 0.82, h * 0.32), Offset(w * 0.18, h * 0.68), s);
      case AMIcon.bolt:
        final b = Path()
          ..moveTo(w * 0.56, h * 0.12)
          ..lineTo(w * 0.24, h * 0.54)
          ..lineTo(w * 0.50, h * 0.54)
          ..lineTo(w * 0.44, h * 0.88)
          ..lineTo(w * 0.76, h * 0.46)
          ..lineTo(w * 0.50, h * 0.46)
          ..close();
        canvas.drawPath(b, f);
      case AMIcon.link:
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.12, h * 0.37, w * 0.44, h * 0.26), Radius.circular(h * 0.13)), s);
        canvas.drawRRect(RRect.fromRectAndRadius(Rect.fromLTWH(w * 0.44, h * 0.37, w * 0.44, h * 0.26), Radius.circular(h * 0.13)), s);
      case AMIcon.file:
        final doc = Path()
          ..moveTo(w * 0.24, h * 0.14)
          ..lineTo(w * 0.58, h * 0.14)
          ..lineTo(w * 0.76, h * 0.32)
          ..lineTo(w * 0.76, h * 0.86)
          ..lineTo(w * 0.24, h * 0.86)
          ..close();
        canvas.drawPath(doc, s);
      case AMIcon.eye:
        final eye = Path()
          ..moveTo(w * 0.12, h * 0.5)
          ..quadraticBezierTo(w * 0.5, h * 0.12, w * 0.88, h * 0.5)
          ..quadraticBezierTo(w * 0.5, h * 0.88, w * 0.12, h * 0.5);
        canvas.drawPath(eye, s);
        canvas.drawCircle(Offset(w * 0.5, h * 0.5), w * 0.13, f);
      case AMIcon.people:
        canvas.drawCircle(Offset(w * 0.38, h * 0.36), w * 0.14, f);
        canvas.drawArc(Rect.fromLTWH(w * 0.14, h * 0.54, w * 0.48, h * 0.42), math.pi, math.pi, true, f);
        canvas.drawCircle(Offset(w * 0.68, h * 0.40), w * 0.11, f);
        canvas.drawArc(Rect.fromLTWH(w * 0.50, h * 0.56, w * 0.36, h * 0.34), math.pi, math.pi, true, f);
      case AMIcon.grid:
        for (var r = 0; r < 2; r++) {
          for (var c = 0; c < 2; c++) {
            canvas.drawRRect(
              RRect.fromRectAndRadius(Rect.fromLTWH(w * (0.16 + c * 0.38), h * (0.16 + r * 0.38), w * 0.30, h * 0.30), Radius.circular(w * 0.08)),
              f,
            );
          }
        }
      case AMIcon.wave:
        final path = Path()
          ..moveTo(w * 0.1, h * 0.56)
          ..quadraticBezierTo(w * 0.30, h * 0.22, w * 0.5, h * 0.52)
          ..quadraticBezierTo(w * 0.70, h * 0.82, w * 0.90, h * 0.38);
        canvas.drawPath(path, s);
    }
  }

  @override
  bool shouldRepaint(covariant _AMGlyphPainter old) => old.icon != icon || old.color != color || old.filled != filled;
}

/// Signature Apple Music Album Cover Artwork tile (with optional live pulsing equalizer!).
class AlbumCoverArt extends StatelessWidget {
  final String seed;
  final double size;
  final double radius;
  final bool isActive;
  final bool isFinished;
  final bool bigShadow;

  const AlbumCoverArt({
    super.key,
    required this.seed,
    this.size = 54,
    this.radius = 12,
    this.isActive = false,
    this.isFinished = false,
    this.bigShadow = false,
  });

  @override
  Widget build(BuildContext context) {
    final cols = artworkGradientFor(seed);
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [cols[0], cols[1], cols[2]],
        ),
        boxShadow: [
          BoxShadow(
            color: cols[0].withValues(alpha: bigShadow ? 0.38 : 0.22),
            blurRadius: bigShadow ? 32 : 10,
            offset: Offset(0, bigShadow ? 16 : 4),
          ),
        ],
      ),
      child: Stack(
        children: [
          // Subtle glass sheen curve
          Positioned.fill(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(radius),
              child: CustomPaint(painter: _ArtSheenPainter()),
            ),
          ),
          Center(
            child: isActive
                ? EqualizerBars(size: size * 0.34, color: const Color(0xFFFFFFFF))
                : AMGlyph(
                    isFinished ? AMIcon.check : AMIcon.download,
                    size: size * 0.36,
                    color: const Color(0xFFFFFFFF).withValues(alpha: 0.92),
                    strokeWidth: size > 120 ? 3.5 : 2.2,
                  ),
          ),
        ],
      ),
    );
  }
}

class _ArtSheenPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawCircle(
      Offset(size.width * 0.25, size.height * 0.20),
      size.width * 0.65,
      Paint()
        ..shader = const RadialGradient(
          colors: [Color(0x36FFFFFF), Color(0x00FFFFFF)],
        ).createShader(Rect.fromCircle(center: Offset(size.width * 0.25, size.height * 0.20), radius: size.width * 0.65)),
    );
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}

/// Live animated Apple Music equalizer bars for actively downloading artwork!
class EqualizerBars extends StatefulWidget {
  final double size;
  final Color color;
  const EqualizerBars({super.key, this.size = 20, required this.color});

  @override
  State<EqualizerBars> createState() => _EqualizerBarsState();
}

class _EqualizerBarsState extends State<EqualizerBars> with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(vsync: this, duration: const Duration(milliseconds: 900))..repeat();

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _c,
      builder: (_, _) => CustomPaint(
        size: Size.square(widget.size),
        painter: _EqPainter(_c.value * math.pi * 2, widget.color),
      ),
    );
  }
}

class _EqPainter extends CustomPainter {
  final double phase;
  final Color color;
  _EqPainter(this.phase, this.color);

  @override
  void paint(Canvas canvas, Size size) {
    const bars = 4;
    final bw = size.width / (bars * 2 - 1);
    for (var i = 0; i < bars; i++) {
      final frac = 0.28 + 0.72 * ((math.sin(phase + i * 1.4) + 1) * 0.5);
      final bh = size.height * frac;
      canvas.drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH(i * bw * 2, size.height - bh, bw, bh), Radius.circular(bw / 2)),
        Paint()..color = color,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _EqPainter old) => old.phase != phase;
}

/// Authentic Apple Music Floating Mini-Player hovering above the tab bar!
class AppleMiniPlayer extends StatelessWidget {
  final SessionModel session;
  final VoidCallback onExpand;
  final VoidCallback onTogglePause;

  const AppleMiniPlayer({
    super.key,
    required this.session,
    required this.onExpand,
    required this.onTogglePause,
  });

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final isDownloading = !session.finished && !session.isPaused;

    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
      child: GestureDetector(
        onTap: () {
          HapticFeedback.selectionClick();
          onExpand();
        },
        child: ClipRRect(
          borderRadius: BorderRadius.circular(16),
          child: BackdropFilter(
            filter: ImageFilter.blur(sigmaX: 28, sigmaY: 28),
            child: Container(
              height: 60,
              decoration: BoxDecoration(
                color: p.tabBarBg,
                borderRadius: BorderRadius.circular(16),
                border: Border.all(color: p.hairline.withValues(alpha: p.isDark ? 0.5 : 0.8), width: 0.7),
                boxShadow: [BoxShadow(color: p.shadow, blurRadius: 20, offset: const Offset(0, 6))],
              ),
              child: Stack(
                children: [
                  Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 10),
                    child: Row(
                      children: [
                        AlbumCoverArt(
                          seed: session.name,
                          size: 42,
                          radius: 9,
                          isActive: isDownloading && session.downloadMbps > 0.05,
                          isFinished: session.finished,
                        ),
                        const SizedBox(width: 11),
                        Expanded(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                session.name,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: musicStyle(color: p.text, size: 14, weight: FontWeight.w600),
                              ),
                              const SizedBox(height: 1),
                              Text(
                                session.finished
                                    ? 'Finished in ${fmtElapsed(session.elapsedSecs)} · Tap to open'
                                    : '${session.downloadMbps.toStringAsFixed(1)} MB/s · ${session.progressPct.round()}% · ${fmtSessionTiming(session.elapsedSecs, session.etaSecs, finished: session.finished, paused: session.isPaused)}',
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: musicStyle(color: p.textSecondary, size: 11.5, weight: FontWeight.w500, tabular: true),
                              ),
                            ],
                          ),
                        ),
                        GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: () {
                            HapticFeedback.lightImpact();
                            if (session.finished) {
                              onExpand();
                            } else {
                              onTogglePause();
                            }
                          },
                          child: Padding(
                            padding: const EdgeInsets.all(10),
                            child: AMGlyph(
                              session.finished
                                  ? AMIcon.chevronRight
                                  : (session.isPaused ? AMIcon.play : AMIcon.pause),
                              size: 20,
                              color: p.text,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  // Razor-thin Apple Music progress line along bottom edge
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: 0,
                    child: LayoutBuilder(
                      builder: (_, c) => Container(
                        height: 2.5,
                        color: p.fill.withValues(alpha: 0.4),
                        alignment: Alignment.centerLeft,
                        child: AnimatedContainer(
                          duration: const Duration(milliseconds: 300),
                          width: c.maxWidth * (session.progressPct / 100.0).clamp(0.0, 1.0),
                          color: session.finished ? p.green : p.accent,
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Authentic Apple Music Frosted Floating Tab Bar!
class AppleTabBar extends StatelessWidget {
  final int selected;
  final ValueChanged<int> onSelect;
  const AppleTabBar({super.key, required this.selected, required this.onSelect});

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    const items = [
      (AMIcon.home, 'Home'),
      (AMIcon.search, 'Discover'),
      (AMIcon.queue, 'Downloads'),
      (AMIcon.live, 'Live'),
      (AMIcon.settings, 'Settings'),
    ];

    return SafeArea(
      top: false,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(999),
          child: BackdropFilter(
            filter: ImageFilter.blur(sigmaX: 28, sigmaY: 28),
            child: Container(
              height: 60,
              padding: const EdgeInsets.symmetric(horizontal: 6),
              decoration: BoxDecoration(
                color: p.tabBarBg,
                borderRadius: BorderRadius.circular(999),
                border: Border.all(color: p.hairline.withValues(alpha: p.isDark ? 0.5 : 0.8), width: 0.7),
                boxShadow: [BoxShadow(color: p.shadow, blurRadius: 20, offset: const Offset(0, 6))],
              ),
              child: Row(
                children: List.generate(items.length, (i) {
                  final active = i == selected;
                  final col = active ? p.accent : p.textSecondary;
                  return Expanded(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () {
                        HapticFeedback.selectionClick();
                        onSelect(i);
                      },
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          AMGlyph(items[i].$1, size: 22, color: col, filled: active, strokeWidth: 1.9),
                          const SizedBox(height: 2),
                          Text(
                            items[i].$2,
                            style: musicStyle(
                              color: col,
                              size: 10.5,
                              weight: active ? FontWeight.w700 : FontWeight.w500,
                              tracking: -0.1,
                            ),
                          ),
                        ],
                      ),
                    ),
                  );
                }),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Interactive sleek RawTorrent brand emblem with spring bounce, crimson glow ring, and chime!
class RawTorrentLogoButton extends StatefulWidget {
  final double size;
  final VoidCallback? onTap;
  const RawTorrentLogoButton({super.key, this.size = 38, this.onTap});

  @override
  State<RawTorrentLogoButton> createState() => _RawTorrentLogoButtonState();
}

class _RawTorrentLogoButtonState extends State<RawTorrentLogoButton> with SingleTickerProviderStateMixin {
  late final AnimationController _pulse = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 520),
  );

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  void _trigger() {
    HapticFeedback.lightImpact();
    _pulse.forward(from: 0);
    widget.onTap?.call();
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.size;
    return GestureDetector(
      onTap: _trigger,
      child: AnimatedBuilder(
        animation: _pulse,
        builder: (_, child) {
          final t = Curves.easeOutCubic.transform(_pulse.value);
          final bump = _pulse.isAnimating ? 1.0 + math.sin(t * math.pi) * 0.16 : 1.0;
          final ringScale = 1.0 + t * 0.55;
          final ringAlpha = _pulse.isAnimating ? (1.0 - t) * 0.7 : 0.0;
          return SizedBox(
            width: s,
            height: s,
            child: Stack(
              alignment: Alignment.center,
              clipBehavior: Clip.none,
              children: [
                if (ringAlpha > 0.01)
                  Transform.scale(
                    scale: ringScale,
                    child: Container(
                      width: s,
                      height: s,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(s * 0.28),
                        border: Border.all(
                          color: const Color(0xFFFA243C).withValues(alpha: ringAlpha),
                          width: 2.2,
                        ),
                      ),
                    ),
                  ),
                Transform.scale(scale: bump, child: child),
              ],
            ),
          );
        },
        child: Container(
          width: s,
          height: s,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(s * 0.26),
            boxShadow: [
              BoxShadow(
                color: const Color(0xFFFA243C).withValues(alpha: 0.28),
                blurRadius: 10,
                offset: const Offset(0, 3),
              ),
            ],
          ),
          clipBehavior: Clip.antiAlias,
          child: Image.asset('assets/images/logo.png', fit: BoxFit.cover),
        ),
      ),
    );
  }
}

/// Apple Music Large Title Header with optional leading logo & circular theme toggle button.
class AppleLargeHeader extends StatelessWidget {
  final String title;
  final Widget? leading;
  final Widget? trailing;
  final bool isDark;
  final VoidCallback onToggleTheme;

  const AppleLargeHeader({
    super.key,
    required this.title,
    this.leading,
    this.trailing,
    required this.isDark,
    required this.onToggleTheme,
  });

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 12, 20, 10),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          if (leading != null) ...[
            leading!,
            const SizedBox(width: 10),
          ],
          Expanded(
            child: Text(
              title,
              style: musicStyle(color: p.text, size: 34, weight: FontWeight.w800, tracking: -1.1),
            ),
          ),
          if (trailing != null) ...[
            trailing!,
            const SizedBox(width: 10),
          ],
          GestureDetector(
            onTap: () {
              HapticFeedback.selectionClick();
              onToggleTheme();
            },
            child: Container(
              width: 36,
              height: 36,
              alignment: Alignment.center,
              decoration: BoxDecoration(color: p.fill, shape: BoxShape.circle),
              child: AMGlyph(isDark ? AMIcon.sun : AMIcon.moon, size: 18, color: isDark ? p.amber : p.text),
            ),
          ),
        ],
      ),
    );
  }
}

/// Clean Apple Music / iOS Settings switch.
class AppleSwitch extends StatelessWidget {
  final bool value;
  final ValueChanged<bool> onChanged;
  const AppleSwitch({super.key, required this.value, required this.onChanged});

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onChanged(!value);
      },
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 220),
        curve: Curves.easeOutCubic,
        width: 50,
        height: 30,
        padding: const EdgeInsets.all(2.5),
        decoration: BoxDecoration(
          color: value ? p.green : p.fill,
          borderRadius: BorderRadius.circular(999),
        ),
        child: AnimatedAlign(
          duration: const Duration(milliseconds: 220),
          curve: Curves.easeOutCubic,
          alignment: value ? Alignment.centerRight : Alignment.centerLeft,
          child: Container(
            width: 25,
            height: 25,
            decoration: BoxDecoration(
              color: const Color(0xFFFFFFFF),
              shape: BoxShape.circle,
              boxShadow: [BoxShadow(color: const Color(0x30000000), blurRadius: 4, offset: const Offset(0, 2))],
            ),
          ),
        ),
      ),
    );
  }
}

/// Clean iOS segmented control with Apple Music polish.
class AppleSegmented extends StatelessWidget {
  final List<String> labels;
  final int selected;
  final ValueChanged<int> onSelect;

  const AppleSegmented({super.key, required this.labels, required this.selected, required this.onSelect});

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    return Container(
      height: 34,
      padding: const EdgeInsets.all(2.5),
      decoration: BoxDecoration(color: p.fill, borderRadius: BorderRadius.circular(9)),
      child: LayoutBuilder(
        builder: (_, c) {
          final w = c.maxWidth / labels.length;
          return Stack(
            children: [
              AnimatedPositioned(
                duration: const Duration(milliseconds: 220),
                curve: Curves.easeOutCubic,
                left: w * selected,
                top: 0,
                bottom: 0,
                width: w,
                child: Container(
                  decoration: BoxDecoration(
                    color: p.isDark ? p.cardElevated : const Color(0xFFFFFFFF),
                    borderRadius: BorderRadius.circular(7),
                    boxShadow: p.isDark ? null : [BoxShadow(color: const Color(0x18000000), blurRadius: 4, offset: const Offset(0, 1))],
                  ),
                ),
              ),
              Row(
                children: List.generate(labels.length, (i) {
                  final active = i == selected;
                  return Expanded(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () {
                        HapticFeedback.selectionClick();
                        onSelect(i);
                      },
                      child: Center(
                        child: Text(
                          labels[i],
                          style: musicStyle(color: p.text, size: 12.5, weight: active ? FontWeight.w700 : FontWeight.w500),
                        ),
                      ),
                    ),
                  );
                }),
              ),
            ],
          );
        },
      ),
    );
  }
}

/// Clean thin Apple Music slider.
class AppleSlider extends StatelessWidget {
  final double value;
  final double min;
  final double max;
  final ValueChanged<double> onChanged;

  const AppleSlider({super.key, required this.value, required this.min, required this.max, required this.onChanged});

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final frac = ((value - min) / math.max(0.001, max - min)).clamp(0.0, 1.0);
    return LayoutBuilder(
      builder: (_, c) {
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => onChanged(min + (d.localPosition.dx / c.maxWidth).clamp(0.0, 1.0) * (max - min)),
          onHorizontalDragUpdate: (d) => onChanged(min + (d.localPosition.dx / c.maxWidth).clamp(0.0, 1.0) * (max - min)),
          child: SizedBox(
            height: 28,
            child: Stack(
              alignment: Alignment.centerLeft,
              children: [
                Container(height: 4, width: c.maxWidth, decoration: BoxDecoration(color: p.fill, borderRadius: BorderRadius.circular(999))),
                Container(height: 4, width: c.maxWidth * frac, decoration: BoxDecoration(color: p.accent, borderRadius: BorderRadius.circular(999))),
                Positioned(
                  left: (c.maxWidth - 22) * frac,
                  child: Container(
                    width: 22,
                    height: 22,
                    decoration: BoxDecoration(
                      color: const Color(0xFFFFFFFF),
                      shape: BoxShape.circle,
                      boxShadow: [BoxShadow(color: const Color(0x30000000), blurRadius: 6, offset: const Offset(0, 2))],
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Apple Music–style rounded input bar (Search / Paste link).
class AppleInputBar extends StatefulWidget {
  final TextEditingController controller;
  final String placeholder;
  final AMIcon icon;
  final VoidCallback? onPaste;

  const AppleInputBar({super.key, required this.controller, required this.placeholder, required this.icon, this.onPaste});

  @override
  State<AppleInputBar> createState() => _AppleInputBarState();
}

class _AppleInputBarState extends State<AppleInputBar> {
  final FocusNode _focus = FocusNode();

  void _onChanged() {
    if (mounted) setState(() {});
  }

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onChanged);
    _focus.addListener(_onChanged);
  }

  @override
  void didUpdateWidget(covariant AppleInputBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller.removeListener(_onChanged);
      widget.controller.addListener(_onChanged);
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onChanged);
    _focus.removeListener(_onChanged);
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final empty = widget.controller.text.isEmpty;
    return GestureDetector(
      onTap: () => _focus.requestFocus(),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        decoration: BoxDecoration(color: p.fill, borderRadius: BorderRadius.circular(12)),
        child: Row(
          children: [
            AMGlyph(widget.icon, size: 17, color: p.textSecondary),
            const SizedBox(width: 8),
            Expanded(
              child: Stack(
                alignment: Alignment.centerLeft,
                children: [
                  if (empty)
                    Text(widget.placeholder, maxLines: 1, overflow: TextOverflow.ellipsis, style: musicStyle(color: p.textSecondary, size: 15, weight: FontWeight.w400)),
                  EditableText(
                    controller: widget.controller,
                    focusNode: _focus,
                    style: musicStyle(color: p.text, size: 15, weight: FontWeight.w500),
                    cursorColor: p.accent,
                    backgroundCursorColor: p.accentSoft,
                    maxLines: 1,
                  ),
                ],
              ),
            ),
            if (!empty)
              GestureDetector(
                onTap: () => widget.controller.clear(),
                child: AMGlyph(AMIcon.close, size: 15, color: p.textSecondary),
              )
            else if (widget.onPaste != null)
              GestureDetector(
                onTap: widget.onPaste,
                child: Text('Paste', style: musicStyle(color: p.accent, size: 13.5, weight: FontWeight.w600)),
              ),
          ],
        ),
      ),
    );
  }
}

/// Clean Apple Music pill action button.
class AppleButton extends StatelessWidget {
  final String label;
  final AMIcon? icon;
  final Color color;
  final Color textColor;
  final VoidCallback? onTap;
  final bool expand;

  const AppleButton({
    super.key,
    required this.label,
    this.icon,
    required this.color,
    this.textColor = const Color(0xFFFFFFFF),
    this.onTap,
    this.expand = false,
  });

  @override
  Widget build(BuildContext context) {
    final btn = GestureDetector(
      onTap: onTap == null
          ? null
          : () {
              HapticFeedback.lightImpact();
              onTap!();
            },
      child: Opacity(
        opacity: onTap == null ? 0.5 : 1.0,
        child: Container(
          height: 48,
          padding: const EdgeInsets.symmetric(horizontal: 20),
          decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(14)),
          child: Row(
            mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (icon != null) ...[
                AMGlyph(icon!, size: 17, color: textColor, strokeWidth: 2.2),
                const SizedBox(width: 8),
              ],
              Text(label, style: musicStyle(color: textColor, size: 15.5, weight: FontWeight.w600)),
            ],
          ),
        ),
      ),
    );
    return expand ? SizedBox(width: double.infinity, child: btn) : btn;
  }
}

/// Clean Apple Music bottom sheet overlay with blurred scrim.
class AppleModalSheet extends StatelessWidget {
  final Widget child;
  final VoidCallback onDismiss;
  const AppleModalSheet({super.key, required this.child, required this.onDismiss});

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final bottomInset = MediaQuery.of(context).viewInsets.bottom;
    return Stack(
      children: [
        Positioned.fill(
          child: GestureDetector(
            onTap: onDismiss,
            child: BackdropFilter(
              filter: ImageFilter.blur(sigmaX: 12, sigmaY: 12),
              child: Container(color: const Color(0x55000000)),
            ),
          ),
        ),
        Align(
          alignment: Alignment.bottomCenter,
          child: SafeArea(
            top: false,
            child: ConstrainedBox(
              constraints: BoxConstraints(
                maxHeight: MediaQuery.of(context).size.height * 0.85,
              ),
              child: Container(
                width: double.infinity,
                margin: EdgeInsets.fromLTRB(10, 0, 10, bottomInset + 14),
                padding: const EdgeInsets.fromLTRB(20, 10, 20, 22),
                decoration: BoxDecoration(
                  color: p.cardElevated,
                  borderRadius: BorderRadius.circular(28),
                  boxShadow: [BoxShadow(color: p.shadow, blurRadius: 28, offset: const Offset(0, -4))],
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 38,
                      height: 4.5,
                      margin: const EdgeInsets.only(bottom: 16),
                      decoration: BoxDecoration(color: p.hairline, borderRadius: BorderRadius.circular(999)),
                    ),
                    Flexible(
                      child: SingleChildScrollView(
                        child: child,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

/// Reusable Apple Music tracklist row for Queue & Recently Added.
class AppleTrackRow extends StatelessWidget {
  final SessionModel session;
  final VoidCallback onTap;
  final VoidCallback onMore;
  final bool showDivider;

  const AppleTrackRow({
    super.key,
    required this.session,
    required this.onTap,
    required this.onMore,
    this.showDivider = true,
  });

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final active = !session.finished && !session.isPaused && session.downloadMbps > 0.05;
    final warn = (session.finished || session.isPaused)
        ? null
        : stallWarningInfo(
            stallStatus: session.stallStatus,
            stallSecs: session.stallSecs,
            liveSeeders: session.liveSeeders,
            errorMessage: session.errorMessage,
          );
    final subtitle = session.finished
        ? '${fmtSize(session.totalBytes)} · Done in ${fmtElapsed(session.elapsedSecs)} · ↑ ${fmtSize(session.uploadedBytes)}'
        : '${session.downloadMbps.toStringAsFixed(1)} MB/s · ↑ ${session.uploadMbps.toStringAsFixed(2)} · ${session.progressPct.round()}% · ${fmtElapsed(session.elapsedSecs)} · ${fmtEtaWithStall(session.etaSecs, finished: false, paused: session.isPaused, stallStatus: session.stallStatus, stallSecs: session.stallSecs)}';

    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 8),
            child: Row(
              children: [
                AlbumCoverArt(seed: session.name, size: 52, radius: 10, isActive: active, isFinished: session.finished),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        session.name,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: musicStyle(color: p.text, size: 15.5, weight: FontWeight.w600),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        subtitle,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: musicStyle(color: session.finished ? p.green : p.textSecondary, size: 13, tabular: true),
                      ),
                      if (warn != null)
                        Padding(
                          padding: const EdgeInsets.only(top: 2),
                          child: Text(
                            '⚠ ${warn.$1}',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: musicStyle(
                              color: warn.$2 ? p.accent : p.amber,
                              size: 11.5,
                              weight: FontWeight.w700,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () {
                    HapticFeedback.selectionClick();
                    onMore();
                  },
                  child: Padding(
                    padding: const EdgeInsets.all(8),
                    child: AMGlyph(AMIcon.more, size: 19, color: p.textSecondary),
                  ),
                ),
              ],
            ),
          ),
          if (showDivider)
            Padding(
              padding: const EdgeInsets.only(left: 84, right: 20),
              child: Container(height: 0.6, color: p.hairline),
            ),
        ],
      ),
    );
  }
}
