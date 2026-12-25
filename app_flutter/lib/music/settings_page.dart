import 'package:flutter/widgets.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

/// Pure iOS / Apple Music grouped inset Settings screen.
/// Strictly two modes only: Informative Mode (full UI) and UI Off Mode (destroys UI/Flutter VM).
class SettingsPage extends StatelessWidget {
  final AppSettings settings;
  final String version;
  final String downloadPath;
  final double ramGiB;
  final String? lastError;
  final bool isDark;
  final VoidCallback onToggleTheme;
  final ValueChanged<AppSettings> onChange;
  final VoidCallback onEnterUiOff;
  final VoidCallback? onCheckUpdate;
  final bool checkingUpdate;

  const SettingsPage({
    super.key,
    required this.settings,
    required this.version,
    required this.downloadPath,
    required this.ramGiB,
    required this.lastError,
    required this.isDark,
    required this.onToggleTheme,
    required this.onChange,
    required this.onEnterUiOff,
    this.onCheckUpdate,
    this.checkingUpdate = false,
  });

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final s = settings;

    return ColoredBox(
      color: p.groupedBg,
      child: SafeArea(
        bottom: false,
        child: ListView(
          padding: const EdgeInsets.only(bottom: 160),
          children: [
            AppleLargeHeader(title: 'Settings', isDark: isDark, onToggleTheme: onToggleTheme),

            _groupHeader('MODE', p),
            _insetCard(p, [
              Padding(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        _iconBadge(AMIcon.bolt, p.accent),
                        const SizedBox(width: 12),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text('Informative Mode', style: musicStyle(color: p.text, size: 15, weight: FontWeight.w700)),
                              Text('Full speed with live progress, parts & people', style: musicStyle(color: p.textSecondary, size: 12)),
                            ],
                          ),
                        ),
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                          decoration: BoxDecoration(color: p.accentSoft, borderRadius: BorderRadius.circular(999)),
                          child: Text('Active', style: musicStyle(color: p.accent, size: 11.5, weight: FontWeight.w700)),
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),
                    AppleButton(
                      label: 'Switch to UI Off Mode',
                      icon: AMIcon.moon,
                      color: p.fill,
                      textColor: p.text,
                      expand: true,
                      onTap: onEnterUiOff,
                    ),
                    const SizedBox(height: 8),
                    Text(
                      'UI Off Mode switches to a pure black screen showing only ongoing downloads, time remaining, Cancel, and Back to Normal Mode — pausing all charts, animations, and blurs to reduce rendering overhead.',
                      style: musicStyle(color: p.textSecondary, size: 12, height: 1.32),
                    ),
                  ],
                ),
              ),
            ]),

            _groupHeader('APPEARANCE & SOUND', p),
            _insetCard(p, [
              Padding(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text('Theme', style: musicStyle(color: p.text, size: 15, weight: FontWeight.w600)),
                    const SizedBox(height: 10),
                    AppleSegmented(
                      labels: const ['Auto', 'Light', 'Dark'],
                      selected: s.themeMode,
                      onSelect: (v) => onChange(s.copyWith(themeMode: v)),
                    ),
                  ],
                ),
              ),
              _divider(p),
              _switchRow(
                AMIcon.wave,
                p.purple,
                'Sound Effects',
                'Subtle chimes for add, tap, finish & errors',
                s.soundEffects,
                (v) => onChange(s.copyWith(soundEffects: v)),
                p,
              ),
            ]),

            _groupHeader('PROTECTION', p),
            _insetCard(p, [
              _switchRow(AMIcon.wifi, p.blue, 'Wi-Fi Only', 'Pause on mobile data', s.wifiOnly, (v) => onChange(s.copyWith(wifiOnly: v)), p),
              _divider(p),
              _switchRow(AMIcon.cool, p.teal, 'Keep Phone Cool', 'Slow gently when warm', s.thermalGuard, (v) => onChange(s.copyWith(thermalGuard: v)), p),
              _divider(p),
              _switchRow(AMIcon.battery, p.green, 'Battery Saver', 'Pause under ${s.batteryThresholdPct}%', s.batterySaver, (v) => onChange(s.copyWith(batterySaver: v)), p),
              if (s.batterySaver)
                Padding(
                  padding: const EdgeInsets.fromLTRB(56, 0, 16, 10),
                  child: AppleSlider(
                    value: s.batteryThresholdPct.toDouble(),
                    min: 5,
                    max: 45,
                    onChanged: (v) => onChange(s.copyWith(batteryThresholdPct: v.round())),
                  ),
                ),
              _divider(p),
              _switchRow(AMIcon.download, p.accent, 'Auto-Save Files', 'Copy to Downloads when done', s.autoExportDownloads, (v) => onChange(s.copyWith(autoExportDownloads: v)), p),
            ]),

            _groupHeader('ABOUT ENGINE', p),
            _insetCard(p, [
              Padding(
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'RawTorrent Native Engine v$version · ${ramGiB.toStringAsFixed(1)} GB RAM',
                      style: musicStyle(color: p.text, size: 13.5, weight: FontWeight.w600),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      'Always running unrestricted max speed with zero hidden caps.\n$downloadPath',
                      style: musicStyle(color: p.textSecondary, size: 11.5, height: 1.35),
                    ),
                    if (onCheckUpdate != null) ...[
                      const SizedBox(height: 12),
                      AppleButton(
                        label: checkingUpdate ? 'Checking…' : 'Check for Updates',
                        icon: AMIcon.download,
                        color: p.fill,
                        textColor: p.text,
                        expand: true,
                        onTap: checkingUpdate ? null : onCheckUpdate,
                      ),
                    ],
                    if (lastError != null && lastError!.isNotEmpty) ...[
                      const SizedBox(height: 6),
                      Text('Last issue: $lastError', style: musicStyle(color: p.accent, size: 11.5)),
                    ],
                  ],
                ),
              ),
            ]),
          ],
        ),
      ),
    );
  }

  Widget _groupHeader(String text, MusicPalette p) => Padding(
        padding: const EdgeInsets.fromLTRB(34, 18, 20, 6),
        child: Text(text, style: musicStyle(color: p.textSecondary, size: 12, weight: FontWeight.w600, tracking: 0.4)),
      );

  Widget _insetCard(MusicPalette p, List<Widget> children) => Container(
        margin: const EdgeInsets.symmetric(horizontal: 16),
        decoration: BoxDecoration(color: p.card, borderRadius: BorderRadius.circular(14)),
        child: Column(children: children),
      );

  Widget _divider(MusicPalette p) => Padding(
        padding: const EdgeInsets.only(left: 56),
        child: Container(height: 0.6, color: p.hairline),
      );

  Widget _iconBadge(AMIcon icon, Color bg) => Container(
        width: 30,
        height: 30,
        alignment: Alignment.center,
        decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(7)),
        child: AMGlyph(icon, size: 17, color: const Color(0xFFFFFFFF), strokeWidth: 2.0),
      );

  Widget _switchRow(AMIcon icon, Color bg, String title, String sub, bool val, ValueChanged<bool> onChanged, MusicPalette p) => Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Row(
          children: [
            _iconBadge(icon, bg),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title, style: musicStyle(color: p.text, size: 15, weight: FontWeight.w500)),
                  Text(sub, style: musicStyle(color: p.textSecondary, size: 12)),
                ],
              ),
            ),
            AppleSwitch(value: val, onChanged: onChanged),
          ],
        ),
      );
}
