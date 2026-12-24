import 'dart:math' as math;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

class HomePage extends StatelessWidget {
  final SnapshotModel snapshot;
  final List<double> speedHistory;
  final double peakMbps;
  final bool isDark;
  final bool engineReady;
  final String? engineError;
  final VoidCallback onToggleTheme;
  final VoidCallback onAddTap;
  final VoidCallback onRetryEngine;
  final VoidCallback onOpenQueue;
  final VoidCallback onOpenLive;
  final ValueChanged<SessionModel> onOpenPlayer;
  final ValueChanged<SessionModel> onMore;

  const HomePage({
    super.key,
    required this.snapshot,
    required this.speedHistory,
    required this.peakMbps,
    required this.isDark,
    required this.engineReady,
    required this.engineError,
    required this.onToggleTheme,
    required this.onAddTap,
    required this.onRetryEngine,
    required this.onOpenQueue,
    required this.onOpenLive,
    required this.onOpenPlayer,
    required this.onMore,
  });

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final sessions = snapshot.sessions;
    final totalPeers = sessions.fold(0, (sum, s) => sum + s.live);
    final totalSeededBytes = sessions.fold(0, (sum, s) => sum + s.uploadedBytes);
    final totalDownloadedBytes = sessions.fold(0, (sum, s) => sum + s.downloadedBytes);
    final seedingCount = sessions.where((s) => s.finished && !s.isPaused).length;
    final shareRatio = totalDownloadedBytes > 0 ? totalSeededBytes / totalDownloadedBytes : 0.0;

    return SafeArea(
      bottom: false,
      child: ListView(
        padding: const EdgeInsets.only(bottom: 160),
        children: [
          AppleLargeHeader(
            title: 'Home',
            leading: RawTorrentLogoButton(
              size: 38,
              onTap: () => EngineBridge.playSound('logo'),
            ),
            isDark: isDark,
            onToggleTheme: onToggleTheme,
            trailing: GestureDetector(
              onTap: () {
                HapticFeedback.lightImpact();
                onAddTap();
              },
              child: Container(
                height: 36,
                padding: const EdgeInsets.symmetric(horizontal: 14),
                decoration: BoxDecoration(color: p.accent, borderRadius: BorderRadius.circular(999)),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const AMGlyph(AMIcon.plus, size: 15, color: Color(0xFFFFFFFF), strokeWidth: 2.5),
                    const SizedBox(width: 4),
                    Text('Add', style: musicStyle(color: const Color(0xFFFFFFFF), size: 13.5, weight: FontWeight.w700)),
                  ],
                ),
              ),
            ),
          ),

          // Section: Top Picks / Live Summary Carousel (signature Apple Music cards!)
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 4, 20, 12),
            child: Text('Right Now', style: musicStyle(color: p.text, size: 22, weight: FontWeight.w800, tracking: -0.5)),
          ),

          SizedBox(
            height: 248,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 20),
              children: [
                // Featured Hero Card: Live Download Speed
                _FeaturedGradientCard(
                  width: 248,
                  kicker: snapshot.totalDownloadMbps > 0.05 ? 'DOWNLOADING LIVE' : 'READY',
                  headline: '${snapshot.totalDownloadMbps.toStringAsFixed(1)} MB/s',
                  caption: totalPeers > 0
                      ? '$totalPeers people sharing · Peak ${peakMbps.toStringAsFixed(1)} MB/s'
                      : 'Always full speed · Tap to view activity',
                  colors: const [Color(0xFFFA243C), Color(0xFFFF5E3A), Color(0xFF7D1128)],
                  onTap: onOpenLive,
                  bottomVisual: SizedBox(
                    height: 52,
                    width: double.infinity,
                    child: CustomPaint(painter: _MiniWhiteWavePainter(speedHistory)),
                  ),
                ),
                const SizedBox(width: 14),

                // Dynamic cards for active downloads (just like Apple Music Top Picks!)
                for (final s in sessions.take(4)) ...[
                  _FeaturedGradientCard(
                    width: 208,
                    kicker: s.finished ? 'COMPLETED' : '${s.progressPct.round()}% COMPLETE',
                    headline: s.name,
                    caption: s.finished
                        ? '${fmtSize(s.totalBytes)} · Done in ${fmtElapsed(s.elapsedSecs)}'
                        : '${s.downloadMbps.toStringAsFixed(1)} MB/s · ${fmtSessionTiming(s.elapsedSecs, s.etaSecs, finished: s.finished, paused: s.isPaused)}',
                    colors: artworkGradientFor(s.name),
                    onTap: () => onOpenPlayer(s),
                    bottomVisual: Align(
                      alignment: Alignment.bottomLeft,
                      child: !s.finished && !s.isPaused && s.downloadMbps > 0.05
                          ? const EqualizerBars(size: 26, color: Color(0xFFFFFFFF))
                          : AMGlyph(s.finished ? AMIcon.check : AMIcon.play, size: 26, color: const Color(0xFFFFFFFF)),
                    ),
                  ),
                  const SizedBox(width: 14),
                ],

                // Quick Add Card when queue is light
                _FeaturedGradientCard(
                  width: 200,
                  kicker: 'NEW DOWNLOAD',
                  headline: engineError != null ? 'Retry Engine' : 'Add a Link',
                  caption: engineError ?? 'Paste a magnet link or choose a .torrent file',
                  colors: const [Color(0xFF007AFF), Color(0xFF5AC8FA), Color(0xFF1A3A7A)],
                  onTap: engineError != null ? onRetryEngine : onAddTap,
                  bottomVisual: Align(
                    alignment: Alignment.bottomLeft,
                    child: AMGlyph(engineError != null ? AMIcon.bolt : AMIcon.plus, size: 28, color: const Color(0xFFFFFFFF), strokeWidth: 2.5),
                  ),
                ),
              ],
            ),
          ),

          const SizedBox(height: 18),

          // Dedicated Seeding & Upload section
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Container(
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: p.isDark ? p.card : p.groupedBg,
                borderRadius: BorderRadius.circular(18),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text('Seeding & Upload', style: musicStyle(color: p.text, size: 15, weight: FontWeight.w800)),
                      ),
                      Container(
                        padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 3),
                        decoration: BoxDecoration(color: p.green.withValues(alpha: 0.14), borderRadius: BorderRadius.circular(999)),
                        child: Text('$seedingCount seeding', style: musicStyle(color: p.green, size: 11, weight: FontWeight.w700)),
                      ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text('Seeded', style: musicStyle(color: p.textSecondary, size: 11.5)),
                          Text(fmtSize(totalSeededBytes), style: musicStyle(color: p.text, size: 16, weight: FontWeight.w800, tabular: true)),
                        ],
                      ),
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text('Seed Speed', style: musicStyle(color: p.textSecondary, size: 11.5)),
                          Text('↑ ${snapshot.totalUploadMbps.toStringAsFixed(2)} MB/s', style: musicStyle(color: p.green, size: 16, weight: FontWeight.w800, tabular: true)),
                        ],
                      ),
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.end,
                        children: [
                          Text('Ratio', style: musicStyle(color: p.textSecondary, size: 11.5)),
                          Text('${shareRatio.toStringAsFixed(2)}×', style: musicStyle(color: p.text, size: 16, weight: FontWeight.w800, tabular: true)),
                        ],
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  Text('Seeding automatically stops when you close the app.', style: musicStyle(color: p.textSecondary, size: 11.5)),
                ],
              ),
            ),
          ),

          const SizedBox(height: 22),

          // Section: Recently Added Tracklist
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 6),
            child: Row(
              children: [
                Expanded(
                  child: Text('Recently Added', style: musicStyle(color: p.text, size: 22, weight: FontWeight.w800, tracking: -0.5)),
                ),
                if (sessions.isNotEmpty)
                  GestureDetector(
                    onTap: onOpenQueue,
                    child: Text('See All', style: musicStyle(color: p.accent, size: 15, weight: FontWeight.w600)),
                  ),
              ],
            ),
          ),

          if (sessions.isEmpty)
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 12, 20, 0),
              child: Container(
                padding: const EdgeInsets.all(22),
                decoration: BoxDecoration(
                  color: p.isDark ? p.card : p.groupedBg,
                  borderRadius: BorderRadius.circular(18),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      engineReady ? 'Your queue is clear' : 'Starting downloader…',
                      style: musicStyle(color: p.text, size: 18, weight: FontWeight.w700),
                    ),
                    const SizedBox(height: 6),
                    Text(
                      engineError ?? 'Tap Add to start downloading from a magnet link or a .torrent file on your phone.',
                      style: musicStyle(color: p.textSecondary, size: 14, weight: FontWeight.w400, height: 1.35),
                    ),
                    const SizedBox(height: 16),
                    AppleButton(
                      label: engineError != null ? 'Try Again' : 'Add a Download',
                      icon: engineError != null ? AMIcon.bolt : AMIcon.plus,
                      color: p.accent,
                      expand: true,
                      onTap: engineError != null ? onRetryEngine : onAddTap,
                    ),
                  ],
                ),
              ),
            )
          else
            for (var i = 0; i < sessions.take(6).length; i++)
              AppleTrackRow(
                session: sessions[i],
                showDivider: i != math.min(6, sessions.length) - 1,
                onTap: () => onOpenPlayer(sessions[i]),
                onMore: () => onMore(sessions[i]),
              ),
        ],
      ),
    );
  }
}

class _FeaturedGradientCard extends StatelessWidget {
  final double width;
  final String kicker;
  final String headline;
  final String caption;
  final List<Color> colors;
  final Widget bottomVisual;
  final VoidCallback onTap;

  const _FeaturedGradientCard({
    required this.width,
    required this.kicker,
    required this.headline,
    required this.caption,
    required this.colors,
    required this.bottomVisual,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onTap: () {
        HapticFeedback.selectionClick();
        onTap();
      },
      child: Container(
        width: width,
        padding: const EdgeInsets.all(18),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(18),
          gradient: LinearGradient(begin: Alignment.topLeft, end: Alignment.bottomRight, colors: colors),
          boxShadow: [BoxShadow(color: colors[0].withValues(alpha: 0.28), blurRadius: 18, offset: const Offset(0, 8))],
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              kicker,
              style: musicStyle(color: const Color(0xCCFFFFFF), size: 10.5, weight: FontWeight.w800, tracking: 0.9),
            ),
            const SizedBox(height: 6),
            Text(
              headline,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: musicStyle(color: const Color(0xFFFFFFFF), size: 22, weight: FontWeight.w800, tracking: -0.6, height: 1.12),
            ),
            const SizedBox(height: 6),
            Text(
              caption,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: musicStyle(color: const Color(0xDDFFFFFF), size: 12.5, weight: FontWeight.w500, height: 1.25),
            ),
            const Spacer(),
            bottomVisual,
          ],
        ),
      ),
    );
  }
}

class _MiniWhiteWavePainter extends CustomPainter {
  final List<double> samples;
  _MiniWhiteWavePainter(this.samples);

  @override
  void paint(Canvas canvas, Size size) {
    if (samples.length < 2) {
      canvas.drawLine(
        Offset(0, size.height - 6),
        Offset(size.width, size.height - 6),
        Paint()
          ..color = const Color(0x66FFFFFF)
          ..strokeWidth = 2.5
          ..strokeCap = StrokeCap.round,
      );
      return;
    }
    final maxV = math.max(1.0, samples.reduce(math.max));
    final step = size.width / (samples.length - 1);
    final path = Path();
    final fill = Path();
    for (var i = 0; i < samples.length; i++) {
      final x = i * step;
      final y = size.height - 4 - (samples[i] / maxV) * (size.height - 10);
      if (i == 0) {
        path.moveTo(x, y);
        fill.moveTo(x, size.height);
        fill.lineTo(x, y);
      } else {
        path.lineTo(x, y);
        fill.lineTo(x, y);
      }
    }
    fill.lineTo(size.width, size.height);
    fill.close();
    canvas.drawPath(fill, Paint()..color = const Color(0x28FFFFFF));
    canvas.drawPath(
      path,
      Paint()
        ..color = const Color(0xFFFFFFFF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.5
        ..strokeCap = StrokeCap.round,
    );
  }

  @override
  bool shouldRepaint(covariant _MiniWhiteWavePainter old) => true;
}
