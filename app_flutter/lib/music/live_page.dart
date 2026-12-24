import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

/// Apple Music Browse-style "Live" hub with colorful category cards + real interactive viewers!
class LivePage extends StatefulWidget {
  final SnapshotModel snapshot;
  final List<double> speedHistory;
  final bool isDark;
  final VoidCallback onToggleTheme;
  final VoidCallback onOpenMovie;

  const LivePage({
    super.key,
    required this.snapshot,
    required this.speedHistory,
    required this.isDark,
    required this.onToggleTheme,
    required this.onOpenMovie,
  });

  @override
  State<LivePage> createState() => _LivePageState();
}

class _LivePageState extends State<LivePage> with SingleTickerProviderStateMixin {
  int _panel = 0; // 0=People, 1=Parts, 2=Speed, 3=Engine Logs
  bool _showDetails = false;
  List<PeerModel> _peers = const [];
  PieceMapModel? _pieceMap;
  final List<EngineEventModel> _events = [];
  int _lastSeq = 0;
  Timer? _timer;
  late final AnimationController _anim = AnimationController(vsync: this, duration: const Duration(milliseconds: 2200))..repeat();

  SessionModel? get _active {
    final s = widget.snapshot.sessions;
    if (s.isEmpty) return null;
    return s.where((e) => !e.finished).firstOrNull ?? s.first;
  }

  @override
  void initState() {
    super.initState();
    _poll();
    _timer = Timer.periodic(const Duration(milliseconds: 700), (_) => _poll());
  }

  @override
  void dispose() {
    _timer?.cancel();
    _anim.dispose();
    super.dispose();
  }

  Future<void> _poll() async {
    final a = _active;
    try {
      if (_panel == 0 && a != null) {
        final list = await EngineBridge.peers(a.id, includeAll: true);
        if (mounted) setState(() => _peers = list);
      } else if (_panel == 1 && a != null) {
        final pm = await EngineBridge.pieceMap(a.id);
        if (mounted && pm != null) setState(() => _pieceMap = pm);
      } else if (_panel == 3) {
        final fresh = await EngineBridge.events(_lastSeq);
        if (mounted && fresh.isNotEmpty) {
          setState(() {
            for (final e in fresh) {
              _events.insert(0, e);
              if (e.seq > _lastSeq) _lastSeq = e.seq;
            }
            if (_events.length > 80) _events.removeRange(80, _events.length);
          });
        }
      }
    } catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final a = _active;
    final tech = _showDetails;

    return SafeArea(
      bottom: false,
      child: ListView(
        padding: const EdgeInsets.only(bottom: 160),
        children: [
          AppleLargeHeader(
            title: 'Live',
            isDark: widget.isDark,
            onToggleTheme: widget.onToggleTheme,
          ),

          // Signature Apple Music Browse 2x2 colorful rounded category cards
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Column(
              children: [
                Row(
                  children: [
                    Expanded(
                      child: _BrowseTile(
                        title: 'People Sharing',
                        subtitle: '${a?.live ?? 0} connected',
                        icon: AMIcon.people,
                        colors: const [Color(0xFFFA243C), Color(0xFFFF6B4A)],
                        selected: _panel == 0,
                        onTap: () {
                          setState(() => _panel = 0);
                          _poll();
                        },
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: _BrowseTile(
                        title: 'File Parts',
                        subtitle: a == null ? 'No file' : '${a.progressPct.round()}% saved',
                        icon: AMIcon.grid,
                        colors: const [Color(0xFF00B4A0), Color(0xFF34D399)],
                        selected: _panel == 1,
                        onTap: () {
                          setState(() => _panel = 1);
                          _poll();
                        },
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      child: _BrowseTile(
                        title: 'Speed Graph',
                        subtitle: '${widget.snapshot.totalDownloadMbps.toStringAsFixed(1)} MB/s',
                        icon: AMIcon.wave,
                        colors: const [Color(0xFF007AFF), Color(0xFF5AC8FA)],
                        selected: _panel == 2,
                        onTap: () => setState(() => _panel = 2),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: _BrowseTile(
                        title: 'Engine Logs',
                        subtitle: tech ? 'Detailed view' : 'Under the hood',
                        icon: AMIcon.eye,
                        colors: const [Color(0xFF8E2DE2), Color(0xFFC084FC)],
                        selected: _panel == 3,
                        onTap: () {
                          setState(() => _panel = 3);
                          _poll();
                        },
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),

          const SizedBox(height: 14),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: GestureDetector(
              onTap: () {
                HapticFeedback.selectionClick();
                widget.onOpenMovie();
              },
              child: Container(
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(18),
                  gradient: const LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: [Color(0xFFFA243C), Color(0xFFFF6B4A), Color(0xFF7D1128)],
                  ),
                ),
                child: Row(
                  children: [
                    const AMGlyph(AMIcon.play, size: 22, color: Color(0xFFFFFFFF)),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text('Watch: How BitTorrent Works', style: musicStyle(color: const Color(0xFFFFFFFF), size: 15.5, weight: FontWeight.w800)),
                          Text('10-reel animated explainer with neural voice', style: musicStyle(color: const Color(0xDDFFFFFF), size: 12)),
                        ],
                      ),
                    ),
                    const AMGlyph(AMIcon.chevronRight, size: 18, color: Color(0xDDFFFFFF)),
                  ],
                ),
              ),
            ),
          ),

          const SizedBox(height: 20),

          // Live active viewer card
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        switch (_panel) {
                          0 => 'People Sharing',
                          1 => 'File Progress Grid',
                          2 => 'Live Speed Curve',
                          _ => 'Under the Hood',
                        },
                        style: musicStyle(color: p.text, size: 22, weight: FontWeight.w800, tracking: -0.5),
                      ),
                    ),
                    if (_panel == 0 || _panel == 3) ...[
                      Text('IPs', style: musicStyle(color: p.textSecondary, size: 12.5, weight: FontWeight.w600)),
                      const SizedBox(width: 8),
                      AppleSwitch(value: tech, onChanged: (v) => setState(() => _showDetails = v)),
                    ],
                  ],
                ),
                const SizedBox(height: 12),
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.all(16),
                  decoration: BoxDecoration(
                    color: p.isDark ? p.card : p.groupedBg,
                    borderRadius: BorderRadius.circular(20),
                  ),
                  child: switch (_panel) {
                    0 => _buildPeopleViewer(p, tech),
                    1 => _buildPartsViewer(p),
                    2 => _buildSpeedViewer(p),
                    _ => _buildLogsViewer(p),
                  },
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildPeopleViewer(MusicPalette p, bool tech) {
    if (_peers.isEmpty) {
      return SizedBox(
        height: 210,
        child: Center(
          child: Text('Start a download to see people sharing live.', style: musicStyle(color: p.textSecondary, size: 14)),
        ),
      );
    }
    final shown = _peers.take(72).toList();
    return Column(
      children: [
        SizedBox(
          height: 240,
          width: double.infinity,
          child: AnimatedBuilder(
            animation: _anim,
            builder: (_, _) => CustomPaint(
              painter: _ApplePeoplePainter(peers: shown, phase: _anim.value, p: p),
            ),
          ),
        ),
        const SizedBox(height: 12),
        for (final peer in shown.take(8))
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 6),
            child: Row(
              children: [
                Container(
                  width: 9,
                  height: 9,
                  decoration: BoxDecoration(
                    color: peer.stage >= 4 ? p.green : peer.stage == 3 ? p.amber : p.blue,
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    tech ? '${peer.addr} (${peer.kind})' : peer.friendlyName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: musicStyle(color: p.text, size: 13.5, weight: FontWeight.w600),
                  ),
                ),
                Text(
                  tech
                      ? '${peer.verifiedPieces} pcs · ${peer.avgPieceMs}ms'
                      : fmtSize(peer.downloadedBytes),
                  style: musicStyle(color: p.textSecondary, size: 12.5, tabular: true),
                ),
              ],
            ),
          ),
      ],
    );
  }

  Widget _buildPartsViewer(MusicPalette p) {
    final data = _pieceMap;
    if (data == null || data.totalPieces <= 0) {
      return SizedBox(
        height: 200,
        child: Center(child: Text('Parts map appears while downloading.', style: musicStyle(color: p.textSecondary, size: 14))),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text('Green = saved · Orange = downloading now · Grey = waiting', style: musicStyle(color: p.textSecondary, size: 12)),
        const SizedBox(height: 10),
        SizedBox(
          height: 220,
          width: double.infinity,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: InteractiveViewer(
              maxScale: 5,
              child: CustomPaint(painter: _ApplePartsPainter(data: data, p: p)),
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildSpeedViewer(MusicPalette p) {
    return SizedBox(
      height: 200,
      width: double.infinity,
      child: CustomPaint(painter: _AppleSpeedCurvePainter(samples: widget.speedHistory, accent: p.accent, grid: p.hairline)),
    );
  }

  Widget _buildLogsViewer(MusicPalette p) {
    if (_events.isEmpty) {
      return SizedBox(
        height: 160,
        child: Center(child: Text('Listening for engine activity…', style: musicStyle(color: p.textSecondary, size: 13.5))),
      );
    }
    return Column(
      children: _events.take(18).map((e) {
        final dt = DateTime.fromMillisecondsSinceEpoch(e.tsMs);
        final ts = '${dt.hour.toString().padLeft(2, '0')}:${dt.minute.toString().padLeft(2, '0')}:${dt.second.toString().padLeft(2, '0')}';
        return Padding(
          padding: const EdgeInsets.symmetric(vertical: 5),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(ts, style: musicStyle(color: p.textTertiary, size: 11, tabular: true)),
              const SizedBox(width: 8),
              Expanded(
                child: Text('${e.tag}: ${e.message}', style: musicStyle(color: p.text, size: 12, weight: FontWeight.w500)),
              ),
            ],
          ),
        );
      }).toList(),
    );
  }
}

class _BrowseTile extends StatelessWidget {
  final String title;
  final String subtitle;
  final AMIcon icon;
  final List<Color> colors;
  final bool selected;
  final VoidCallback onTap;

  const _BrowseTile({
    required this.title,
    required this.subtitle,
    required this.icon,
    required this.colors,
    required this.selected,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 200),
        height: 108,
        padding: const EdgeInsets.all(14),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(16),
          gradient: LinearGradient(begin: Alignment.topLeft, end: Alignment.bottomRight, colors: colors),
          border: selected ? Border.all(color: const Color(0xFFFFFFFF), width: 2.5) : null,
          boxShadow: [BoxShadow(color: colors[0].withValues(alpha: selected ? 0.36 : 0.18), blurRadius: 12, offset: const Offset(0, 6))],
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            AMGlyph(icon, size: 22, color: const Color(0xFFFFFFFF), filled: true),
            const Spacer(),
            Text(title, style: musicStyle(color: const Color(0xFFFFFFFF), size: 15, weight: FontWeight.w700)),
            Text(subtitle, style: musicStyle(color: const Color(0xDDFFFFFF), size: 11.5, weight: FontWeight.w500)),
          ],
        ),
      ),
    );
  }
}

class _ApplePeoplePainter extends CustomPainter {
  final List<PeerModel> peers;
  final double phase;
  final MusicPalette p;
  _ApplePeoplePainter({required this.peers, required this.phase, required this.p});

  @override
  void paint(Canvas canvas, Size size) {
    final c = Offset(size.width / 2, size.height / 2);
    final maxR = math.min(c.dx, c.dy) - 14;
    for (final f in const [0.35, 0.65, 0.96]) {
      canvas.drawCircle(c, maxR * f, Paint()..color = p.hairline..style = PaintingStyle.stroke..strokeWidth = 1.2);
    }
    for (var i = 0; i < peers.length; i++) {
      final peer = peers[i];
      final f = peer.stage >= 3 ? 0.35 : peer.stage == 2 ? 0.65 : 0.96;
      final ang = (i / peers.length) * math.pi * 2 + phase * math.pi * 0.08 - math.pi / 2;
      final pt = Offset(c.dx + math.cos(ang) * maxR * f, c.dy + math.sin(ang) * maxR * f);
      final col = peer.stage >= 4 ? p.green : peer.stage == 3 ? p.amber : peer.stage == 2 ? p.blue : p.textTertiary;
      canvas.drawLine(c, pt, Paint()..color = col.withValues(alpha: peer.stage >= 3 ? 0.42 : 0.16)..strokeWidth = 1.4);
      canvas.drawCircle(pt, peer.stage >= 3 ? 6 : 4.2, Paint()..color = col);
    }
    canvas.drawCircle(c, 13, Paint()..color = p.accent);
    canvas.drawCircle(c, 5, Paint()..color = const Color(0xFFFFFFFF));
  }

  @override
  bool shouldRepaint(covariant _ApplePeoplePainter old) => old.phase != phase;
}

class _ApplePartsPainter extends CustomPainter {
  final PieceMapModel data;
  final MusicPalette p;
  _ApplePartsPainter({required this.data, required this.p});

  @override
  void paint(Canvas canvas, Size size) {
    final total = data.totalPieces;
    final aspect = (size.width / math.max(1.0, size.height)).clamp(0.4, 3.0);
    final cols = math.max(1, math.sqrt(total * aspect).ceil());
    final rows = math.max(1, (total / cols).ceil());
    final cw = size.width / cols;
    final ch = size.height / rows;
    final gap = cw > 5 ? 1.5 : 0.0;
    for (var i = 0; i < total; i++) {
      final col = data.hasPiece(i) ? p.green : data.inflight.contains(i) ? p.amber : p.fill;
      canvas.drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH((i % cols) * cw, (i / cols).floor() * ch, math.max(1, cw - gap), math.max(1, ch - gap)), const Radius.circular(2)),
        Paint()..color = col,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _ApplePartsPainter old) => true;
}

class _AppleSpeedCurvePainter extends CustomPainter {
  final List<double> samples;
  final Color accent;
  final Color grid;
  _AppleSpeedCurvePainter({required this.samples, required this.accent, required this.grid});

  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 1; i <= 3; i++) {
      final y = size.height * (i / 4);
      canvas.drawLine(Offset(0, y), Offset(size.width, y), Paint()..color = grid..strokeWidth = 1);
    }
    if (samples.length < 2) return;
    final maxV = math.max(1.0, samples.reduce(math.max));
    final step = size.width / (samples.length - 1);
    final line = Path();
    final fill = Path()..moveTo(0, size.height);
    for (var i = 0; i < samples.length; i++) {
      final x = i * step;
      final y = size.height - 8 - (samples[i] / maxV) * (size.height - 20);
      if (i == 0) {
        line.moveTo(x, y);
      } else {
        line.lineTo(x, y);
      }
      fill.lineTo(x, y);
    }
    fill.lineTo(size.width, size.height);
    fill.close();
    canvas.drawPath(
      fill,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [accent.withValues(alpha: 0.25), const Color(0x00FFFFFF)],
        ).createShader(Offset.zero & size),
    );
    canvas.drawPath(line, Paint()..color = accent..style = PaintingStyle.stroke..strokeWidth = 2.8..strokeCap = StrokeCap.round);
  }

  @override
  bool shouldRepaint(covariant _AppleSpeedCurvePainter old) => true;
}
