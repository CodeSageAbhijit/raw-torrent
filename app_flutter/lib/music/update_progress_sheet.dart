import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

/// Animated, stage-by-stage in-app updater sheet so users always see
/// real progress, download speed, SHA-256 verification, and helpful tips.
class UpdateProgressSheet extends StatefulWidget {
  final String version;
  final UpdateProgress progress;
  final String? error;
  final VoidCallback onRetry;
  final VoidCallback onClose;

  const UpdateProgressSheet({
    super.key,
    required this.version,
    required this.progress,
    this.error,
    required this.onRetry,
    required this.onClose,
  });

  @override
  State<UpdateProgressSheet> createState() => _UpdateProgressSheetState();
}

class _UpdateProgressSheetState extends State<UpdateProgressSheet>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse;
  Timer? _tipTimer;
  int _tipIndex = 0;

  static const _tips = [
    'Tip: Use UI Off Mode when downloading huge files to cut rendering overhead.',
    'Tip: You can pick individual sub-files from any multi-file torrent before finishing.',
    'Tip: Every update is checked against its SHA-256 digest before Android installs it.',
    'Tip: Keep Waiting lets you snooze stall warnings on rare 1-seeder swarms.',
    'Tip: RawTorrent keeps zero hidden speed caps — full wire speed on Wi-Fi or 5G.',
  ];

  @override
  void initState() {
    super.initState();
    _pulse = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 1600),
    )..repeat();
    _tipTimer = Timer.periodic(const Duration(seconds: 4), (_) {
      if (mounted) setState(() => _tipIndex = (_tipIndex + 1) % _tips.length);
    });
  }

  @override
  void dispose() {
    _pulse.dispose();
    _tipTimer?.cancel();
    super.dispose();
  }

  int _stageRank(String stage) => switch (stage) {
        'connecting' => 0,
        'downloading' => 1,
        'verifying' => 2,
        'installing' => 3,
        'done' => 4,
        _ => -1,
      };

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final prog = widget.progress;
    final hasErr = widget.error != null && widget.error!.isNotEmpty;
    final rank = hasErr ? -1 : _stageRank(prog.stage);
    final frac = prog.totalBytes > 0
        ? (prog.bytesDownloaded / prog.totalBytes).clamp(0.0, 1.0)
        : (rank >= 2 ? 1.0 : 0.0);
    final pct = (frac * 100).round();

    const stages = [
      ('connecting', 'Connect & fetch checksum'),
      ('downloading', 'Download verified APK'),
      ('verifying', 'Verify SHA-256 & package'),
      ('installing', 'Launch Android installer'),
    ];

    return Container(
      color: const Color(0xBB000000),
      alignment: Alignment.center,
      padding: const EdgeInsets.all(20),
      child: Container(
        width: double.infinity,
        constraints: const BoxConstraints(maxWidth: 420),
        padding: const EdgeInsets.all(22),
        decoration: BoxDecoration(
          color: p.cardElevated,
          borderRadius: BorderRadius.circular(26),
          border: Border.all(
            color: hasErr ? p.accent : p.hairline,
            width: hasErr ? 1.4 : 1.0,
          ),
          boxShadow: [
            BoxShadow(color: p.shadow, blurRadius: 32, offset: const Offset(0, 14)),
          ],
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Animated pulsing header orb
            Row(
              children: [
                AnimatedBuilder(
                  animation: _pulse,
                  builder: (_, _) {
                    final wave = 0.5 + 0.5 * math.sin(_pulse.value * math.pi * 2);
                    return Container(
                      width: 50,
                      height: 50,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        gradient: LinearGradient(
                          colors: hasErr
                              ? [const Color(0xFFFF453A), const Color(0xFF8B1538)]
                              : prog.stage == 'done'
                                  ? [const Color(0xFF30D158), const Color(0xFF0B6E3A)]
                                  : [p.accent, const Color(0xFFFF6B4A)],
                        ),
                        boxShadow: [
                          BoxShadow(
                            color: (hasErr
                                    ? const Color(0xFFFF453A)
                                    : prog.stage == 'done'
                                        ? const Color(0xFF30D158)
                                        : p.accent)
                                .withValues(alpha: 0.25 + 0.30 * wave),
                            blurRadius: 12 + 12 * wave,
                            spreadRadius: 1 + 2 * wave,
                          ),
                        ],
                      ),
                      child: AMGlyph(
                        hasErr
                            ? AMIcon.close
                            : prog.stage == 'done'
                                ? AMIcon.check
                                : AMIcon.download,
                        size: 22,
                        color: const Color(0xFFFFFFFF),
                      ),
                    );
                  },
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        hasErr
                            ? 'Update Paused'
                            : prog.stage == 'done'
                                ? 'Ready to Install!'
                                : 'Updating to ${widget.version}',
                        style: musicStyle(
                          color: p.text,
                          size: 18,
                          weight: FontWeight.w800,
                          tracking: -0.4,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        hasErr ? widget.error! : prog.message,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: musicStyle(
                          color: hasErr ? p.accent : p.textSecondary,
                          size: 12.5,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 18),

            // Animated shimmer progress bar
            AnimatedBuilder(
              animation: _pulse,
              builder: (_, _) => LayoutBuilder(
                builder: (_, c) {
                  final fillW = prog.stage == 'connecting'
                      ? c.maxWidth * 0.22
                      : c.maxWidth * frac;
                  final shimmerX = (c.maxWidth + 90) * _pulse.value - 90;
                  return ClipRRect(
                    borderRadius: BorderRadius.circular(999),
                    child: Container(
                      height: 10,
                      width: c.maxWidth,
                      color: p.fill,
                      child: Stack(
                        children: [
                          AnimatedContainer(
                            duration: const Duration(milliseconds: 180),
                            width: fillW.clamp(0.0, c.maxWidth),
                            height: 10,
                            decoration: BoxDecoration(
                              borderRadius: BorderRadius.circular(999),
                              gradient: LinearGradient(
                                colors: hasErr
                                    ? [p.accent, p.accent]
                                    : prog.stage == 'done'
                                        ? [p.green, const Color(0xFF34D399)]
                                        : [p.accent, const Color(0xFFFF9F0A)],
                              ),
                            ),
                          ),
                          if (!hasErr && prog.stage != 'done')
                            Positioned(
                              left: shimmerX,
                              top: 0,
                              bottom: 0,
                              child: Container(
                                width: 70,
                                decoration: const BoxDecoration(
                                  gradient: LinearGradient(
                                    colors: [
                                      Color(0x00FFFFFF),
                                      Color(0x66FFFFFF),
                                      Color(0x00FFFFFF),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  );
                },
              ),
            ),
            const SizedBox(height: 7),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  prog.totalBytes > 0
                      ? '${fmtSize(prog.bytesDownloaded)} / ${fmtSize(prog.totalBytes)}'
                      : (prog.shaPrefix.isNotEmpty
                          ? 'SHA-256: ${prog.shaPrefix}…'
                          : 'Preparing…'),
                  style: musicStyle(
                    color: p.textSecondary,
                    size: 11.5,
                    weight: FontWeight.w600,
                    tabular: true,
                  ),
                ),
                Text(
                  prog.speedMbps > 0.05 && prog.stage == 'downloading'
                      ? '${prog.speedMbps.toStringAsFixed(1)} MB/s · $pct%'
                      : '$pct%',
                  style: musicStyle(
                    color: p.text,
                    size: 11.5,
                    weight: FontWeight.w800,
                    tabular: true,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 16),

            // 4-step live checklist
            Container(
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: p.groupedBg,
                borderRadius: BorderRadius.circular(14),
              ),
              child: Column(
                children: [
                  for (var i = 0; i < stages.length; i++) ...[
                    if (i > 0) const SizedBox(height: 9),
                    Row(
                      children: [
                        Container(
                          width: 18,
                          height: 18,
                          alignment: Alignment.center,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: rank > i
                                ? p.green
                                : rank == i && !hasErr
                                    ? p.accent
                                    : p.fill,
                          ),
                          child: rank > i
                              ? const AMGlyph(
                                  AMIcon.check,
                                  size: 11,
                                  color: Color(0xFFFFFFFF),
                                  strokeWidth: 2.6,
                                )
                              : rank == i && !hasErr
                                  ? Container(
                                      width: 6,
                                      height: 6,
                                      decoration: const BoxDecoration(
                                        color: Color(0xFFFFFFFF),
                                        shape: BoxShape.circle,
                                      ),
                                    )
                                  : null,
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            stages[i].$2,
                            style: musicStyle(
                              color: rank >= i ? p.text : p.textTertiary,
                              size: 12.5,
                              weight: rank == i ? FontWeight.w700 : FontWeight.w500,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ],
              ),
            ),
            const SizedBox(height: 12),

            // Rotating engaging tip
            AnimatedSwitcher(
              duration: const Duration(milliseconds: 300),
              child: Text(
                _tips[_tipIndex],
                key: ValueKey(_tipIndex),
                style: musicStyle(
                  color: p.textSecondary,
                  size: 11.5,
                  height: 1.32,
                ),
              ),
            ),
            const SizedBox(height: 14),

            if (hasErr || prog.stage == 'done')
              Row(
                children: [
                  Expanded(
                    child: AppleButton(
                      label: 'Close',
                      color: p.fill,
                      textColor: p.text,
                      expand: true,
                      onTap: widget.onClose,
                    ),
                  ),
                  if (hasErr) ...[
                    const SizedBox(width: 8),
                    Expanded(
                      child: AppleButton(
                        label: 'Retry',
                        color: p.accent,
                        expand: true,
                        onTap: widget.onRetry,
                      ),
                    ),
                  ],
                ],
              )
            else
              Text(
                'Keep RawTorrent open — downloads stay safely intact.',
                style: musicStyle(color: p.textTertiary, size: 11),
              ),
          ],
        ),
      ),
    );
  }
}
