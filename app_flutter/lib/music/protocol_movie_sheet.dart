import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

class _Beat {
  final double start;
  final double end;
  final String caption;
  const _Beat(this.start, this.end, this.caption);
}

class _Reel {
  final String label;
  final double durationSecs;
  final Color color;
  final List<_Beat> beats;
  const _Reel(this.label, this.durationSecs, this.color, this.beats);
}

const _reels = <_Reel>[
  _Reel('01 · Slice It', 11.4, Color(0xFFFA243C), [
    _Beat(0.05, 1.72, 'Start with one huge file.'),
    _Beat(1.72, 4.88, 'The creator slices it into tiny equal pieces.'),
    _Beat(4.88, 8.55, 'Each piece gets its own secret SHA fingerprint.'),
    _Beat(8.55, 11.32, 'Zip those up → you get a magnet link.'),
  ]),
  _Reel('02 · Find Peers', 10.99, Color(0xFF007AFF), [
    _Beat(0.05, 2.87, 'Open that link — knowing zero people.'),
    _Beat(2.87, 7.51, 'Blast pings: Trackers · DHT · PEX · Wi-Fi.'),
    _Beat(7.51, 8.25, 'Boom.'),
    _Beat(8.25, 10.91, 'Real IP addresses fly right back!'),
  ]),
  _Reel('03 · Handshake', 19.51, Color(0xFF8E2DE2), [
    _Beat(0.05, 3.39, 'Before any data moves: the Handshake.'),
    _Beat(3.39, 7.11, 'Step 1 · Open TCP / uTP socket.'),
    _Beat(7.11, 11.51, 'Step 2 · Swap 68B Handshake (match infohash).'),
    _Beat(11.50, 14.65, 'Step 3 · Trade BITFIELD checklist.'),
    _Beat(14.65, 16.25, 'Step 4 · Send INTERESTED.'),
    _Beat(16.25, 17.85, 'Step 5 · UNCHOKE!'),
    _Beat(17.85, 19.44, 'Green light to download.'),
  ]),
  _Reel('04 · Pipeline', 12.24, Color(0xFF00B4A0), [
    _Beat(0.05, 1.87, 'Zoom into a single piece.'),
    _Beat(1.87, 5.04, 'Cut it into 16 KiB blocks.'),
    _Beat(5.05, 8.58, 'Fire dozens of REQUESTs — never waiting.'),
    _Beat(8.58, 12.16, 'Data pours down the pipe at full speed!'),
  ]),
  _Reel('05 · Peer 2 Joins', 13.15, Color(0xFFF59E0B), [
    _Beat(0.05, 2.29, 'Here’s where torrents get crazy fast.'),
    _Beat(2.29, 4.14, 'A 2nd peer joins the party.'),
    _Beat(4.14, 6.84, 'Creator sends Piece #0 → Peer 2.'),
    _Beat(6.84, 10.27, 'Meanwhile, Peer 1 uploads Piece #2!'),
    _Beat(10.27, 13.07, 'Every downloader becomes a helper.'),
  ]),
  _Reel('06 · The Swarm', 12.93, Color(0xFFFA2D48), [
    _Beat(0.05, 2.48, 'Put everyone together → a SWARM.'),
    _Beat(2.48, 5.33, 'Leechers download & share together.'),
    _Beat(5.32, 8.56, 'Seeders hit 100% and keep uploading.'),
    _Beat(8.56, 9.96, 'Stuck on a slow peer?'),
    _Beat(9.97, 12.86, 'Smart Rescue steals it from a fast one!'),
  ]),
  _Reel('07 · SHA Verify', 12.81, Color(0xFF28A745), [
    _Beat(0.05, 1.98, 'How do we block garbage data?'),
    _Beat(1.98, 5.66, 'Every piece hits the SHA hash scanner.'),
    _Beat(5.66, 6.82, 'Exact match?'),
    _Beat(6.82, 8.96, 'Locked in ✓ and shared with everyone.'),
    _Beat(8.96, 10.30, 'One bad bit?'),
    _Beat(10.30, 12.73, 'Smashed ✗ and downloaded again.'),
  ]),
  _Reel('08 · Final File', 11.93, Color(0xFF30D158), [
    _Beat(0.05, 3.30, 'Pieces drop in totally out of order.'),
    _Beat(3.30, 6.48, 'Each knows its exact seat on your disk.'),
    _Beat(6.48, 9.48, 'Snaps right in — zero extra copying.'),
    _Beat(9.48, 11.85, 'One complete, byte-perfect file.'),
  ]),
  _Reel('09 · Why Faster?', 14.52, Color(0xFFFF6B4A), [
    _Beat(0.05, 2.37, 'Why is a torrent faster than normal downloads?'),
    _Beat(2.37, 6.95, 'Normal: 1 server = traffic jam.'),
    _Beat(6.96, 11.05, 'Torrent: dozens of devices blast pieces at once!'),
    _Beat(11.04, 14.44, 'Zero bottleneck → pipe stays packed at max speed.'),
  ]),
  _Reel('10 · Give & Take', 17.54, Color(0xFF34D399), [
    _Beat(0.05, 3.12, 'Torrents survive on a Give & Take rule.'),
    _Beat(3.12, 7.59, 'Share pieces back → faster download rewards!'),
    _Beat(7.59, 13.50, 'Everyone leaves at 100%? 0 seeders = DEAD torrent.'),
    _Beat(13.51, 17.47, 'Seeding keeps the file alive for newcomers.'),
  ]),
];

/// Full-screen 60 FPS Instagram-Reel-style BitTorrent explainer matching GPUI desktop visual fidelity.
class ProtocolMovieSheet extends StatefulWidget {
  final VoidCallback onClose;
  const ProtocolMovieSheet({super.key, required this.onClose});

  @override
  State<ProtocolMovieSheet> createState() => _ProtocolMovieSheetState();
}

class _ProtocolMovieSheetState extends State<ProtocolMovieSheet> {
  int _reel = 0;
  bool _playing = true;
  bool _voiceOn = true;
  double _elapsed = 0.0;
  double _animT = 0.0;
  Timer? _tick;
  final ScrollController _pillCtrl = ScrollController();

  @override
  void initState() {
    super.initState();
    EngineBridge.playNarration(0);
    _tick = Timer.periodic(const Duration(milliseconds: 16), (_) {
      if (!_playing || !mounted) return;
      final dur = _reels[_reel].durationSecs + 0.6;
      setState(() {
        _animT += 0.016;
        _elapsed += 0.016;
        if (_elapsed >= dur) {
          _reel = (_reel + 1) % _reels.length;
          _elapsed = 0.0;
          _scrollPillTo(_reel);
          if (_voiceOn) EngineBridge.playNarration(_reel);
        }
      });
    });
  }

  void _scrollPillTo(int idx) {
    if (!_pillCtrl.hasClients) return;
    final target = (idx * 104.0 - 80.0).clamp(0.0, _pillCtrl.position.maxScrollExtent);
    _pillCtrl.animateTo(target, duration: const Duration(milliseconds: 240), curve: Curves.easeOutCubic);
  }

  void _go(int idx, {bool playClick = true}) {
    HapticFeedback.selectionClick();
    if (playClick) EngineBridge.playSound('nav');
    final next = idx.clamp(0, _reels.length - 1);
    setState(() {
      _reel = next;
      _elapsed = 0.0;
    });
    _scrollPillTo(next);
    if (_voiceOn && _playing) {
      EngineBridge.playNarration(_reel);
    } else {
      EngineBridge.stopNarration();
    }
  }

  @override
  void dispose() {
    _tick?.cancel();
    _pillCtrl.dispose();
    EngineBridge.stopNarration();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final reel = _reels[_reel];
    final frac = (_elapsed / reel.durationSecs).clamp(0.0, 1.0);
    var beatIdx = 0;
    var beatProg = 0.0;
    var caption = reel.beats.first.caption;
    for (var i = 0; i < reel.beats.length; i++) {
      final b = reel.beats[i];
      if (_elapsed < b.end || i == reel.beats.length - 1) {
        beatIdx = i;
        beatProg = ((_elapsed - b.start) / math.max(0.2, b.end - b.start)).clamp(0.0, 1.0);
        caption = b.caption;
        break;
      }
    }
    final pop = Curves.easeOutCubic.transform((beatProg * 4.8).clamp(0.0, 1.0));

    return Container(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color.lerp(const Color(0xFF14141B), reel.color, 0.10)!,
            const Color(0xFF060609),
          ],
        ),
      ),
      child: SafeArea(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(14, 10, 14, 14),
          child: Column(
            children: [
              // Header row: badge + timer + voice toggle + close
              Row(
                children: [
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 5),
                    decoration: BoxDecoration(
                      color: const Color(0x66000000),
                      borderRadius: BorderRadius.circular(999),
                      border: Border.all(color: reel.color.withValues(alpha: 0.72)),
                    ),
                    child: Text(reel.label, style: musicStyle(color: reel.color, size: 12, weight: FontWeight.w800)),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    '${_elapsed.clamp(0, reel.durationSecs).round()}s / ${reel.durationSecs.round()}s',
                    style: musicStyle(color: const Color(0xAAFFFFFF), size: 11.5, weight: FontWeight.w700, tabular: true),
                  ),
                  const Spacer(),
                  GestureDetector(
                    onTap: () {
                      HapticFeedback.selectionClick();
                      setState(() => _voiceOn = !_voiceOn);
                      if (_voiceOn && _playing) {
                        EngineBridge.playNarration(_reel);
                      } else {
                        EngineBridge.stopNarration();
                      }
                    },
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 6),
                      margin: const EdgeInsets.only(right: 8),
                      decoration: BoxDecoration(
                        color: _voiceOn ? reel.color.withValues(alpha: 0.24) : const Color(0x22FFFFFF),
                        borderRadius: BorderRadius.circular(999),
                        border: Border.all(color: _voiceOn ? reel.color.withValues(alpha: 0.6) : const Color(0x22FFFFFF)),
                      ),
                      child: Text(_voiceOn ? 'Voice On' : 'Muted', style: musicStyle(color: const Color(0xFFFFFFFF), size: 11.5, weight: FontWeight.w700)),
                    ),
                  ),
                  GestureDetector(
                    onTap: () {
                      EngineBridge.stopNarration();
                      widget.onClose();
                    },
                    child: Container(
                      width: 34,
                      height: 34,
                      alignment: Alignment.center,
                      decoration: const BoxDecoration(color: Color(0x22FFFFFF), shape: BoxShape.circle),
                      child: const AMGlyph(AMIcon.close, size: 16, color: Color(0xFFFFFFFF)),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 10),

              // Main dark cinema stage card (matches GPUI desktop stage!)
              Expanded(
                child: Container(
                  width: double.infinity,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(24),
                    gradient: const LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [Color(0xFF17171F), Color(0xFF050507)],
                    ),
                    border: Border.all(color: const Color(0x24FFFFFF), width: 1.0),
                    boxShadow: [
                      BoxShadow(color: reel.color.withValues(alpha: 0.14), blurRadius: 32, offset: const Offset(0, 12)),
                    ],
                  ),
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(24),
                    child: Stack(
                      children: [
                        // Subtle ambient radial glow matching reel accent
                        Positioned.fill(
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: RadialGradient(
                                center: const Alignment(0, -0.1),
                                radius: 0.9,
                                colors: [reel.color.withValues(alpha: 0.12), const Color(0x00000000)],
                              ),
                            ),
                          ),
                        ),

                        // Tap left/right stage to skip like Instagram Stories
                        Positioned.fill(
                          child: GestureDetector(
                            behavior: HitTestBehavior.opaque,
                            onTapUp: (d) {
                              final w = MediaQuery.of(context).size.width;
                              if (d.globalPosition.dx < w * 0.35) {
                                _go((_reel - 1 + _reels.length) % _reels.length);
                              } else {
                                _go((_reel + 1) % _reels.length);
                              }
                            },
                            child: _reel == 2
                                ? Padding(
                                    padding: const EdgeInsets.only(top: 44, bottom: 96),
                                    child: _TwoLineHandshakeDiagram(beat: beatIdx, bp: beatProg, t: _animT),
                                  )
                                : Padding(
                                    padding: const EdgeInsets.only(top: 32, bottom: 88),
                                    child: CustomPaint(
                                      size: Size.infinite,
                                      painter: _ReelMotionPainter(reel: _reel, beat: beatIdx, bp: beatProg, t: _animT),
                                    ),
                                  ),
                          ),
                        ),

                        // Top Instagram Stories segmented progress bars
                        Positioned(
                          top: 14,
                          left: 14,
                          right: 14,
                          child: Row(
                            children: List.generate(_reels.length, (i) {
                              final f = i < _reel ? 1.0 : (i == _reel ? frac : 0.0);
                              return Expanded(
                                child: Container(
                                  height: 3,
                                  margin: const EdgeInsets.symmetric(horizontal: 1.5),
                                  decoration: BoxDecoration(color: const Color(0x33FFFFFF), borderRadius: BorderRadius.circular(999)),
                                  alignment: Alignment.centerLeft,
                                  child: FractionallySizedBox(
                                    widthFactor: f,
                                    child: Container(
                                      decoration: BoxDecoration(color: const Color(0xFFFFFFFF), borderRadius: BorderRadius.circular(999)),
                                    ),
                                  ),
                                ),
                              );
                            }),
                          ),
                        ),

                        // Single kinetic bold Reel caption anchored at bottom inside stage
                        Positioned(
                          left: 14,
                          right: 14,
                          bottom: 16,
                          child: Transform.translate(
                            offset: Offset(0, (1.0 - pop) * 14),
                            child: Opacity(
                              opacity: 0.35 + pop * 0.65,
                              child: Container(
                                width: double.infinity,
                                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                                decoration: BoxDecoration(
                                  color: const Color(0xB8000000),
                                  borderRadius: BorderRadius.circular(18),
                                  border: Border.all(color: reel.color.withValues(alpha: 0.60)),
                                ),
                                child: Text(
                                  caption,
                                  textAlign: TextAlign.center,
                                  style: musicStyle(color: const Color(0xFFFFFFFF), size: 17.5, weight: FontWeight.w800, height: 1.24),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 12),

              // Horizontal Reel selector pills (exact parity with GPUI desktop!)
              SizedBox(
                height: 34,
                child: ListView.separated(
                  controller: _pillCtrl,
                  scrollDirection: Axis.horizontal,
                  itemCount: _reels.length,
                  separatorBuilder: (_, _) => const SizedBox(width: 6),
                  itemBuilder: (_, i) {
                    final r = _reels[i];
                    final sel = i == _reel;
                    return GestureDetector(
                      onTap: () => _go(i),
                      child: AnimatedContainer(
                        duration: const Duration(milliseconds: 180),
                        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: sel ? r.color : const Color(0x18FFFFFF),
                          borderRadius: BorderRadius.circular(999),
                          border: Border.all(color: sel ? r.color : const Color(0x22FFFFFF)),
                        ),
                        child: Text(
                          r.label,
                          style: musicStyle(
                            color: sel ? const Color(0xFFFFFFFF) : const Color(0xBBFFFFFF),
                            size: 11.5,
                            weight: sel ? FontWeight.w800 : FontWeight.w600,
                          ),
                        ),
                      ),
                    );
                  },
                ),
              ),
              const SizedBox(height: 12),

              // Playback controls: Prev · Play/Pause · Replay · Next
              Row(
                children: [
                  Expanded(
                    child: AppleButton(
                      label: 'Prev',
                      color: const Color(0x22FFFFFF),
                      expand: true,
                      onTap: () => _go((_reel - 1 + _reels.length) % _reels.length),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    flex: 2,
                    child: AppleButton(
                      label: _playing ? 'Pause' : 'Play',
                      icon: _playing ? AMIcon.pause : AMIcon.play,
                      color: reel.color,
                      expand: true,
                      onTap: () {
                        EngineBridge.playSound('toggle');
                        setState(() => _playing = !_playing);
                        if (_playing && _voiceOn) {
                          EngineBridge.playNarration(_reel);
                        } else {
                          EngineBridge.stopNarration();
                        }
                      },
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    flex: 12,
                    child: AppleButton(
                      label: 'Replay',
                      color: const Color(0x22FFFFFF),
                      expand: true,
                      onTap: () => _go(_reel),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: AppleButton(
                      label: 'Next',
                      color: const Color(0x22FFFFFF),
                      expand: true,
                      onTap: () => _go((_reel + 1) % _reels.length),
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Classic 2-vertical-line TCP-style sequence diagram with animated arrows & traveling packets!
class _TwoLineHandshakeDiagram extends StatelessWidget {
  final int beat;
  final double bp;
  final double t;
  const _TwoLineHandshakeDiagram({required this.beat, required this.bp, required this.t});

  @override
  Widget build(BuildContext context) {
    final activeStep = switch (beat) {
      0 => 99,
      1 => 0,
      2 => 1,
      3 => 2,
      4 => 3,
      _ => 4,
    };
    const steps = [
      ('1. TCP SYN / uTP', 0xFF0A84FF, 1), // 1 = left->right
      ('2. HANDSHAKE (68B)', 0xFFBF5AF2, 0), // 0 = bidirectional
      ('3. BITFIELD', 0xFF40C8E0, -1), // -1 = right->left
      ('4. INTERESTED', 0xFFFF9F0A, 1),
      ('5. UNCHOKE ✓', 0xFF30D158, -1),
    ];
    final rightCol = activeStep >= 4 ? const Color(0xFF30D158) : const Color(0xFFBF5AF2);

    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
      child: Column(
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              _badge('YOU · Phone', const Color(0xFF0A84FF)),
              _badge('PEER · Server', rightCol),
            ],
          ),
          const SizedBox(height: 10),
          Expanded(
            child: LayoutBuilder(
              builder: (context, constraints) {
                final w = constraints.maxWidth;
                final h = constraints.maxHeight;
                const leftX = 48.0;
                final rightX = w - 48.0;
                return Stack(
                  children: [
                    // Animated TCP vertical lifelines + arrows + sliding packets
                    Positioned.fill(
                      child: CustomPaint(
                        painter: _HandshakeSequencePainter(
                          activeStep: activeStep,
                          leftX: leftX,
                          rightX: rightX,
                          rightCol: rightCol,
                          t: t,
                        ),
                      ),
                    ),
                    // Step pill labels positioned directly above each arrow
                    for (var i = 0; i < steps.length; i++)
                      Positioned(
                        left: leftX + 8,
                        right: w - rightX + 8,
                        top: (h / (steps.length + 1)) * (i + 1) - 24,
                        child: Center(
                          child: Opacity(
                            opacity: activeStep == i ? 1.0 : (activeStep != 99 && i < activeStep ? 0.80 : 0.25),
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
                              decoration: BoxDecoration(
                                color: activeStep == i
                                    ? Color(steps[i].$2).withValues(alpha: 0.28)
                                    : const Color(0xAA0C0C12),
                                borderRadius: BorderRadius.circular(999),
                                border: Border.all(
                                  color: (activeStep != 99 && i <= activeStep)
                                      ? Color(steps[i].$2)
                                      : const Color(0x33FFFFFF),
                                ),
                              ),
                              child: Text(
                                steps[i].$1,
                                style: musicStyle(
                                  color: (activeStep != 99 && i <= activeStep)
                                      ? Color(steps[i].$2)
                                      : const Color(0x88FFFFFF),
                                  size: 10.5,
                                  weight: FontWeight.w800,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                );
              },
            ),
          ),
        ],
      ),
    );
  }

  Widget _badge(String label, Color col) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 5),
        decoration: BoxDecoration(
          color: col.withValues(alpha: 0.18),
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: col),
        ),
        child: Text(label, style: musicStyle(color: col, size: 11, weight: FontWeight.w800)),
      );
}

class _HandshakeSequencePainter extends CustomPainter {
  final int activeStep;
  final double leftX;
  final double rightX;
  final Color rightCol;
  final double t;

  _HandshakeSequencePainter({
    required this.activeStep,
    required this.leftX,
    required this.rightX,
    required this.rightCol,
    required this.t,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final h = size.height;
    // Two classic vertical lifelines
    canvas.drawLine(
      Offset(leftX, 0),
      Offset(leftX, h),
      Paint()..color = const Color(0x990A84FF)..strokeWidth = 3..strokeCap = StrokeCap.round,
    );
    canvas.drawLine(
      Offset(rightX, 0),
      Offset(rightX, h),
      Paint()..color = rightCol.withValues(alpha: 0.65)..strokeWidth = 3..strokeCap = StrokeCap.round,
    );

    const stepMeta = [
      (0xFF0A84FF, 1),
      (0xFFBF5AF2, 0),
      (0xFF40C8E0, -1),
      (0xFFFF9F0A, 1),
      (0xFF30D158, -1),
    ];

    for (var i = 0; i < stepMeta.length; i++) {
      final y = (h / (stepMeta.length + 1)) * (i + 1) + 4;
      final reached = activeStep != 99 && i <= activeStep;
      final isNow = activeStep == i;
      final col = Color(stepMeta[i].$1);
      final dir = stepMeta[i].$2;
      final linePaint = Paint()
        ..color = col.withValues(alpha: isNow ? 0.95 : (reached ? 0.55 : 0.16))
        ..strokeWidth = isNow ? 2.6 : 1.6
        ..strokeCap = StrokeCap.round;

      canvas.drawLine(Offset(leftX + 4, y), Offset(rightX - 4, y), linePaint);

      // Arrowheads
      if (dir >= 0) {
        final ax = rightX - 6;
        canvas.drawLine(Offset(ax - 7, y - 5), Offset(ax, y), linePaint);
        canvas.drawLine(Offset(ax - 7, y + 5), Offset(ax, y), linePaint);
      }
      if (dir <= 0) {
        final ax = leftX + 6;
        canvas.drawLine(Offset(ax + 7, y - 5), Offset(ax, y), linePaint);
        canvas.drawLine(Offset(ax + 7, y + 5), Offset(ax, y), linePaint);
      }

      // Live traveling glowing dot on the active step!
      if (isNow) {
        final f = (t * 0.95) % 1.0;
        if (dir == 1) {
          _dot(canvas, leftX + (rightX - leftX) * f, y, col);
        } else if (dir == -1) {
          _dot(canvas, rightX - (rightX - leftX) * f, y, col);
        } else {
          _dot(canvas, leftX + (rightX - leftX) * f, y, col);
          _dot(canvas, rightX - (rightX - leftX) * f, y, const Color(0xFFFA243C));
        }
      }
    }
  }

  void _dot(Canvas canvas, double x, double y, Color col) {
    canvas.drawCircle(Offset(x, y), 10, Paint()..color = col.withValues(alpha: 0.30));
    canvas.drawCircle(Offset(x, y), 5.5, Paint()..color = col);
    canvas.drawCircle(Offset(x, y), 2.3, Paint()..color = const Color(0xFFFFFFFF));
  }

  @override
  bool shouldRepaint(covariant _HandshakeSequencePainter old) => old.t != t || old.activeStep != activeStep;
}

enum _DevKind { laptop, server, phone, desktop }

class _ReelMotionPainter extends CustomPainter {
  final int reel;
  final int beat;
  final double bp;
  final double t;
  _ReelMotionPainter({required this.reel, required this.beat, required this.bp, required this.t});

  void _box(Canvas c, double x, double y, double w, double h, Color col, {double r = 8}) {
    if (w <= 0.5 || h <= 0.5) return;
    c.drawRRect(
      RRect.fromRectAndRadius(Rect.fromCenter(center: Offset(x, y), width: w, height: h), Radius.circular(r)),
      Paint()..color = col,
    );
  }

  void _device(Canvas c, double x, double y, double sc, _DevKind kind, Color col) {
    const dark = Color(0xFF0D0D12);
    const white = Color(0xFFFFFFFF);
    // Ambient halo
    _box(c, x, y, 74 * sc, 64 * sc, col.withValues(alpha: 0.16), r: 16);
    switch (kind) {
      case _DevKind.laptop:
        _box(c, x, y - 5 * sc, 54 * sc, 36 * sc, col, r: 6);
        _box(c, x, y - 5 * sc, 46 * sc, 28 * sc, dark, r: 4);
        _box(c, x, y - 8 * sc, 26 * sc, 4 * sc, col, r: 2);
        _box(c, x - 4 * sc, y, 18 * sc, 3 * sc, white.withValues(alpha: 0.65), r: 2);
        _box(c, x, y - 21 * sc, 3 * sc, 3 * sc, white.withValues(alpha: 0.8), r: 2);
        _box(c, x, y + 16 * sc, 68 * sc, 6 * sc, col, r: 3);
      case _DevKind.server:
        _box(c, x, y, 48 * sc, 58 * sc, col, r: 8);
        _box(c, x, y, 40 * sc, 50 * sc, dark, r: 5);
        for (final dy in [-14.0, 0.0, 14.0]) {
          _box(c, x, y + dy * sc, 34 * sc, 10 * sc, col.withValues(alpha: 0.45), r: 3);
          _box(c, x - 11 * sc, y + dy * sc, 4 * sc, 4 * sc, white, r: 2);
          _box(c, x + 7 * sc, y + dy * sc, 14 * sc, 2.5 * sc, col, r: 2);
        }
      case _DevKind.phone:
        _box(c, x, y, 30 * sc, 54 * sc, col, r: 8);
        _box(c, x, y, 24 * sc, 46 * sc, dark, r: 6);
        _box(c, x, y - 19 * sc, 9 * sc, 3 * sc, col, r: 2);
        _box(c, x, y - 2 * sc, 15 * sc, 4 * sc, col, r: 2);
        _box(c, x, y + 19 * sc, 10 * sc, 2 * sc, white.withValues(alpha: 0.8), r: 2);
      case _DevKind.desktop:
        _box(c, x, y - 6 * sc, 56 * sc, 36 * sc, col, r: 6);
        _box(c, x, y - 6 * sc, 48 * sc, 28 * sc, dark, r: 4);
        _box(c, x, y - 6 * sc, 28 * sc, 4 * sc, col, r: 2);
        _box(c, x, y + 16 * sc, 10 * sc, 10 * sc, col, r: 3);
        _box(c, x, y + 22 * sc, 30 * sc, 4 * sc, col, r: 3);
    }
  }

  void _fly(Canvas c, double x1, double y1, double x2, double y2, double prog, double r, Color col) {
    final f = prog % 1.0;
    final x = x1 + (x2 - x1) * f;
    final y = y1 + (y2 - y1) * f - math.sin(f * math.pi) * 14;
    c.drawCircle(Offset(x, y), r * 1.9, Paint()..color = col.withValues(alpha: 0.28));
    c.drawCircle(Offset(x, y), r, Paint()..color = col);
    c.drawCircle(Offset(x, y), r * 0.4, Paint()..color = const Color(0xFFFFFFFF));
  }

  void _ring(Canvas c, double x, double y, double r, Color col) {
    c.drawCircle(Offset(x, y), r, Paint()..color = col..style = PaintingStyle.stroke..strokeWidth = 2.4);
  }

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final h = size.height;
    final cx = w * 0.5;
    final cy = h * 0.5;
    final e = Curves.easeOutBack.transform(bp.clamp(0.0, 1.0));
    final ec = Curves.easeOutCubic.transform(bp.clamp(0.0, 1.0));
    const red = Color(0xFFFA243C);
    const blue = Color(0xFF0A84FF);
    const purple = Color(0xFFBF5AF2);
    const teal = Color(0xFF40C8E0);
    const amber = Color(0xFFFF9F0A);
    const green = Color(0xFF30D158);
    const white = Color(0xFFFFFFFF);
    const dim = Color(0x33FFFFFF);
    const cols = [red, blue, teal, amber, purple, green];

    switch (reel) {
      case 0:
        if (beat == 0) {
          final s = 96 * e + math.sin(t * 4) * 4;
          _ring(canvas, cx, cy, s * 0.85, red.withValues(alpha: 0.25));
          _box(canvas, cx, cy, s, s * 1.2, red, r: 16);
          _box(canvas, cx, cy, s * 0.65, 6, white.withValues(alpha: 0.75), r: 3);
        } else if (beat == 1) {
          for (var i = 0; i < 6; i++) {
            final x = cx + ((i % 3) - 1) * (58 + ec * 26);
            final y = cy + ((i ~/ 3) - 0.5) * (48 + ec * 18) + math.sin(t * 6 + i) * 4;
            _box(canvas, x, y, 50, 38, cols[i]);
          }
          _box(canvas, cx - 120 + ec * 240, cy, 4, 150, white, r: 2);
        } else if (beat == 2) {
          for (var i = 0; i < 6; i++) {
            final x = cx + ((i % 3) - 1) * 76;
            final y = cy + ((i ~/ 3) - 0.5) * 62;
            _box(canvas, x, y, 50, 38, cols[i]);
            final s = Curves.easeOutBack.transform(((bp - i * 0.08) * 2.4).clamp(0.0, 1.0));
            _box(canvas, x, y, 20 * s, 20 * s, white, r: 5);
          }
        } else {
          for (var i = 0; i < 6; i++) {
            final a = (i / 6) * math.pi * 2 + t * 2.2;
            final r = (1 - ec) * 120;
            _box(canvas, cx + math.cos(a) * r, cy + math.sin(a) * r, 22, 22, cols[i]);
          }
          _ring(canvas, cx, cy, 42 + ec * 40, red.withValues(alpha: 0.5));
          _box(canvas, cx, cy, 52 + ec * 40, 52 + ec * 40, red, r: 16);
        }
      case 1:
        if (beat == 0) {
          _ring(canvas, cx, cy, 40 + (t * 36) % 52, blue.withValues(alpha: 0.45));
          _device(canvas, cx, cy, 1.05, _DevKind.phone, red);
        } else if (beat == 1) {
          for (var i = 0; i < 4; i++) {
            final rad = ((t * 95 + i * 42) % 165) + 18;
            _ring(canvas, cx, cy, rad, [blue, purple, teal, amber][i].withValues(alpha: (1 - rad / 183).clamp(0.0, 1.0)));
          }
          _device(canvas, cx, cy, 1.0, _DevKind.phone, red);
        } else {
          final peers = [
            (w * 0.18, h * 0.25, _DevKind.server, green),
            (w * 0.82, h * 0.25, _DevKind.desktop, green),
            (w * 0.18, h * 0.68, _DevKind.laptop, teal),
            (w * 0.82, h * 0.68, _DevKind.phone, green),
            (cx, h * 0.15, _DevKind.server, green),
          ];
          for (var i = 0; i < peers.length; i++) {
            final px = cx + (peers[i].$1 - cx) * e;
            final py = cy + (peers[i].$2 - cy) * e;
            _fly(canvas, px, py, cx, cy, t * 0.9 + i * 0.2, 5.5, peers[i].$4);
            _device(canvas, px, py, 0.72, peers[i].$3, peers[i].$4);
          }
          _device(canvas, cx, cy, 0.92, _DevKind.phone, red);
        }
      case 3:
        if (beat == 0) {
          _ring(canvas, cx, cy, 48 + ec * 30, teal.withValues(alpha: 0.35));
          _box(canvas, cx, cy, 68 + ec * 72, 46 + ec * 48, teal, r: 12);
        } else if (beat == 1) {
          for (var i = 0; i < 8; i++) {
            _box(canvas, cx + ((i % 4) - 1.5) * (36 + ec * 16), cy + ((i ~/ 4) - 0.5) * (32 + ec * 16), 28, 24, teal, r: 5);
          }
        } else if (beat == 2) {
          _device(canvas, w * 0.18, cy, 0.95, _DevKind.server, green);
          _device(canvas, w * 0.82, cy, 0.95, _DevKind.phone, blue);
          for (var k = 0; k < 6; k++) {
            _fly(canvas, w * 0.74, cy - 12, w * 0.26, cy - 12, t * 1.6 + k * 0.16, 5.5, amber);
          }
        } else {
          _device(canvas, w * 0.18, cy, 0.95, _DevKind.server, green);
          _device(canvas, w * 0.82, cy, 0.95, _DevKind.phone, blue);
          for (var k = 0; k < 8; k++) {
            _fly(canvas, w * 0.26, cy + ((k % 3) - 1) * 14, w * 0.74, cy + ((k % 3) - 1) * 14, t * 2.1 + k * 0.12, 6.5, teal);
          }
        }
      case 4:
        final sx = cx;
        final sy = h * 0.24;
        final p1x = w * 0.22;
        final p1y = h * 0.68;
        final p2x = w * 0.78;
        final p2y = h * 0.68;
        _device(canvas, sx, sy, 0.90, _DevKind.server, green);
        _device(canvas, p1x, p1y, 0.90, _DevKind.laptop, beat >= 3 ? amber : blue);
        if (beat >= 1) {
          final x = p2x + (1 - (beat == 1 ? e : 1)) * 120;
          _device(canvas, x, p2y, 0.90, _DevKind.phone, blue);
        }
        if (beat >= 2) {
          _fly(canvas, sx, sy, p2x, p2y, t * 1.4, 7, green);
          _fly(canvas, sx, sy, p1x, p1y, t * 1.4 + 0.5, 5.5, green);
        }
        if (beat >= 3) {
          _fly(canvas, p1x, p1y, p2x, p2y, t * 1.7, 8, amber);
          _ring(canvas, p1x, p1y, 38 + (t * 24) % 24, amber.withValues(alpha: 0.6));
        }
      case 5:
        final pts = [
          (cx, h * 0.18, _DevKind.server, green),
          (w * 0.18, h * 0.44, _DevKind.laptop, amber),
          (w * 0.82, h * 0.44, _DevKind.desktop, blue),
          (w * 0.26, h * 0.76, _DevKind.phone, teal),
          (w * 0.74, h * 0.76, _DevKind.laptop, beat >= 3 ? red : purple),
        ];
        for (var i = 0; i < pts.length; i++) {
          for (var j = i + 1; j < pts.length; j++) {
            canvas.drawLine(Offset(pts[i].$1, pts[i].$2), Offset(pts[j].$1, pts[j].$2), Paint()..color = dim..strokeWidth = 1.4);
            _fly(canvas, pts[i].$1, pts[i].$2, pts[j].$1, pts[j].$2, t * 0.9 + (i + j) * 0.23, 4.5, pts[i].$4);
          }
        }
        for (final pt in pts) {
          _device(canvas, pt.$1, pt.$2, 0.70, pt.$3, pt.$4);
        }
        if (beat >= 4) _fly(canvas, pts[0].$1, pts[0].$2, pts[4].$1, pts[4].$2, t * 2.3, 9, amber);
      case 6:
        _box(canvas, cx, cy, 10, 146, purple, r: 5);
        _box(canvas, cx, cy + math.sin(t * 5) * 54, 46, 6, white, r: 3);
        if (beat <= 1) {
          _box(canvas, w * 0.16 + ec * w * 0.34, cy, 52, 52, teal, r: 10);
        } else if (beat == 2 || beat == 3) {
          final px = cx + ec * w * 0.28;
          _ring(canvas, px, cy, 32 + ec * 50, green.withValues(alpha: 1 - ec * 0.6));
          _box(canvas, px, cy, 56, 56, green, r: 12);
        } else {
          final shake = math.sin(t * 52) * 7;
          for (var k = 0; k < 8; k++) {
            final a = (k / 8) * math.pi * 2;
            final dist = beat == 4 ? 0.0 : ec * 80;
            _box(canvas, cx + w * 0.16 + shake + math.cos(a) * dist, cy + math.sin(a) * dist, beat == 4 ? 42 : 16, beat == 4 ? 42 : 16, red, r: 6);
          }
        }
      case 7:
        const n = 8;
        final sw = (w * 0.84) / n;
        final sx = w * 0.08;
        final by = cy + 16;
        const order = [5, 1, 7, 0, 3, 6, 2, 4];
        final filled = beat >= 3 ? n : math.min(n, ((bp + beat) * 3).floor());
        for (var i = 0; i < n; i++) {
          _box(canvas, sx + (i + 0.5) * sw, by, sw - 4, 42, dim, r: 6);
        }
        for (var k = 0; k < filled; k++) {
          _box(canvas, sx + (order[k] + 0.5) * sw, by, sw - 4, 42, green, r: 6);
        }
        if (filled < n && beat < 3) {
          final tx = sx + (order[filled] + 0.5) * sw;
          final f = Curves.easeOutBack.transform(((t * 2.5) % 1.0).clamp(0.0, 1.0));
          _box(canvas, tx, h * 0.16 + (by - h * 0.16) * f, sw - 8, 36, amber, r: 6);
        }
        if (beat >= 3) {
          _box(canvas, cx, by, w * 0.88, 56, green.withValues(alpha: 0.24), r: 16);
          _box(canvas, cx, by, w * 0.84, 44, green, r: 10);
          _box(canvas, cx, by, w * 0.45, 5, white.withValues(alpha: 0.8), r: 3);
        }
      case 8:
        if (beat <= 1) {
          final sx = w * 0.22;
          _device(canvas, sx, cy, 1.0, _DevKind.server, red);
          for (final c in [(w * 0.78, h * 0.24, _DevKind.laptop), (w * 0.78, cy, _DevKind.phone), (w * 0.78, h * 0.68, _DevKind.desktop)]) {
            canvas.drawLine(Offset(sx, cy), Offset(c.$1, c.$2), Paint()..color = red.withValues(alpha: 0.4)..strokeWidth = 1.6);
            _fly(canvas, sx, cy, c.$1, c.$2, t * 0.35, 5, red);
            _device(canvas, c.$1, c.$2, 0.70, c.$3, const Color(0x66FFFFFF));
          }
        } else {
          final youX = w * 0.78;
          for (final s in [
            (w * 0.20, h * 0.18, _DevKind.server, green),
            (w * 0.16, h * 0.38, _DevKind.desktop, blue),
            (w * 0.20, h * 0.58, _DevKind.laptop, teal),
            (w * 0.30, h * 0.76, _DevKind.phone, amber),
          ]) {
            canvas.drawLine(Offset(s.$1, s.$2), Offset(youX, cy), Paint()..color = s.$4.withValues(alpha: 0.45)..strokeWidth = 1.6);
            _fly(canvas, s.$1, s.$2, youX, cy, t * 1.9, 6.5, s.$4);
            _device(canvas, s.$1, s.$2, 0.70, s.$3, s.$4);
          }
          _device(canvas, youX, cy, 0.98, _DevKind.phone, green);
        }
      default:
        if (beat <= 1) {
          final lx = w * 0.24;
          final rx = w * 0.76;
          final spd = beat == 0 ? 1.0 : 2.0;
          _fly(canvas, lx, cy - 12, rx, cy - 12, t * spd, 7, amber);
          _fly(canvas, rx, cy + 12, lx, cy + 12, t * spd + 0.5, 7, green);
          _device(canvas, lx, cy, 0.95, _DevKind.phone, amber);
          _device(canvas, rx, cy, 0.95, _DevKind.desktop, green);
        } else if (beat == 2) {
          _device(canvas, w * 0.24, h * 0.30, 0.72, _DevKind.server, const Color(0x55FF453A));
          _device(canvas, w * 0.76, h * 0.30, 0.72, _DevKind.desktop, const Color(0x55FF453A));
          _device(canvas, cx, h * 0.62, 0.95, _DevKind.phone, red);
        } else {
          final sx = w * 0.24;
          final px = w * 0.76;
          _fly(canvas, sx, cy, px, cy, t * 1.8, 8, green);
          _device(canvas, sx, cy, 0.98, _DevKind.server, green);
          _device(canvas, px, cy, 0.92, _DevKind.phone, teal);
        }
    }
  }

  @override
  bool shouldRepaint(covariant _ReelMotionPainter old) => old.t != t || old.beat != beat || old.reel != reel;
}
