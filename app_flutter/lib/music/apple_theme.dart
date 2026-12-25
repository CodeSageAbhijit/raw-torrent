import 'package:flutter/widgets.dart';

const String kAppFont = 'PlusJakartaSans';

/// Authentic Apple Music Light & OLED Dark palette.
class MusicPalette {
  final bool isDark;
  final Color bg;
  final Color groupedBg;
  final Color card;
  final Color cardElevated;
  final Color fill;
  final Color hairline;
  final Color text;
  final Color textSecondary;
  final Color textTertiary;
  final Color accent; // Signature Apple Music Pink-Red
  final Color accentSoft;
  final Color green;
  final Color amber;
  final Color blue;
  final Color purple;
  final Color teal;
  final Color tabBarBg;
  final Color shadow;

  const MusicPalette({
    required this.isDark,
    required this.bg,
    required this.groupedBg,
    required this.card,
    required this.cardElevated,
    required this.fill,
    required this.hairline,
    required this.text,
    required this.textSecondary,
    required this.textTertiary,
    required this.accent,
    required this.accentSoft,
    required this.green,
    required this.amber,
    required this.blue,
    required this.purple,
    required this.teal,
    required this.tabBarBg,
    required this.shadow,
  });

  static const light = MusicPalette(
    isDark: false,
    bg: Color(0xFFFFFFFF),
    groupedBg: Color(0xFFF2F2F7),
    card: Color(0xFFFFFFFF),
    cardElevated: Color(0xFFFFFFFF),
    fill: Color(0xFFEEEEF3),
    hairline: Color(0xFFE5E5EA),
    text: Color(0xFF000000),
    textSecondary: Color(0xFF6E6E73),
    textTertiary: Color(0xFF9A9AA0),
    accent: Color(0xFFFA243C),
    accentSoft: Color(0x18FA243C),
    green: Color(0xFF28A745),
    amber: Color(0xFFFF9500),
    blue: Color(0xFF007AFF),
    purple: Color(0xFFAF52DE),
    teal: Color(0xFF00B4A0),
    tabBarBg: Color(0xDDF9F9FB),
    shadow: Color(0x16000000),
  );

  static const dark = MusicPalette(
    isDark: true,
    bg: Color(0xFF000000),
    groupedBg: Color(0xFF000000),
    card: Color(0xFF1C1C1E),
    cardElevated: Color(0xFF2C2C2E),
    fill: Color(0xFF242426),
    hairline: Color(0xFF333336),
    text: Color(0xFFFFFFFF),
    textSecondary: Color(0xFF98989F),
    textTertiary: Color(0xFF6E6E73),
    accent: Color(0xFFFA2D48),
    accentSoft: Color(0x28FA2D48),
    green: Color(0xFF30D158),
    amber: Color(0xFFFF9F0A),
    blue: Color(0xFF0A84FF),
    purple: Color(0xFFBF5AF2),
    teal: Color(0xFF40C8E0),
    tabBarBg: Color(0xDC18181A),
    shadow: Color(0x88000000),
  );
}

class MusicTheme extends InheritedWidget {
  final MusicPalette palette;
  const MusicTheme({super.key, required this.palette, required super.child});

  static MusicPalette of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<MusicTheme>()?.palette ?? MusicPalette.light;

  @override
  bool updateShouldNotify(MusicTheme oldWidget) => palette != oldWidget.palette;
}

TextStyle musicStyle({
  required Color color,
  required double size,
  FontWeight weight = FontWeight.w500,
  double tracking = -0.2,
  double? height,
  bool tabular = false,
}) {
  return TextStyle(
    fontFamily: kAppFont,
    color: color,
    fontSize: size,
    fontWeight: weight,
    letterSpacing: tracking,
    height: height,
    fontFeatures: tabular ? const [FontFeature.tabularFigures()] : null,
  );
}

/// Deterministic rich Apple Music–style artwork gradient per download name.
List<Color> artworkGradientFor(String seed) {
  const palettes = <List<Color>>[
    [Color(0xFFFA243C), Color(0xFFFF6B4A), Color(0xFF8B1538)], // Apple Berry Red
    [Color(0xFF007AFF), Color(0xFF5AC8FA), Color(0xFF1D3B8B)], // Pacific Cobalt
    [Color(0xFF8E2DE2), Color(0xFF4A00E0), Color(0xFF2B0F54)], // Midnight Plum
    [Color(0xFF11998E), Color(0xFF38EF7D), Color(0xFF0B4F4A)], // Emerald Vinyl
    [Color(0xFFFF512F), Color(0xFFDD2476), Color(0xFF6B1037)], // Sunset Rose
    [Color(0xFFF7971E), Color(0xFFFFD200), Color(0xFF9C4D06)], // Golden Hour
    [Color(0xFF1A2980), Color(0xFF26D0CE), Color(0xFF0C184F)], // Deep Lagoon
    [Color(0xFFE94057), Color(0xFFF27121), Color(0xFF8A2387)], // Electric Coral
  ];
  var h = 0;
  for (var i = 0; i < seed.length; i++) {
    h = (h * 31 + seed.codeUnitAt(i)) & 0x7FFFFFFF;
  }
  return palettes[h % palettes.length];
}

String fmtSize(int bytes) {
  if (bytes <= 0) return '0 B';
  final kb = bytes / 1024.0;
  final mb = kb / 1024.0;
  final gb = mb / 1024.0;
  if (gb >= 1.0) return '${gb.toStringAsFixed(2)} GB';
  if (mb >= 1.0) return '${mb.toStringAsFixed(1)} MB';
  if (kb >= 1.0) return '${kb.toStringAsFixed(0)} KB';
  return '$bytes B';
}

String fmtElapsed(int secs) {
  final s = secs < 0 ? 0 : secs;
  if (s < 3600) {
    final m = (s ~/ 60).toString().padLeft(2, '0');
    final r = (s % 60).toString().padLeft(2, '0');
    return '$m:$r';
  }
  final h = s ~/ 3600;
  final m = (s % 3600) ~/ 60;
  return '${h}h ${m.toString().padLeft(2, '0')}m';
}

String fmtEta(int? etaSecs, {required bool finished, required bool paused}) {
  if (finished) return 'Done';
  if (paused) return 'Paused';
  if (etaSecs == null || etaSecs <= 0) return 'Calculating…';
  if (etaSecs < 60) return '${etaSecs}s left';
  if (etaSecs < 3600) return '${etaSecs ~/ 60}m ${(etaSecs % 60).toString().padLeft(2, '0')}s left';
  return '${etaSecs ~/ 3600}h ${(etaSecs % 3600) ~/ 60}m left';
}

String fmtTimeLeft(int total, int done, double mbps, bool finished, bool paused) {
  if (finished) return 'Done';
  if (paused) return 'Paused';
  if (mbps <= 0.05 || total <= done) return 'Starting…';
  final remMb = (total - done) / (1024.0 * 1024.0);
  final sec = (remMb / mbps).round();
  return fmtEta(sec, finished: false, paused: false);
}

String fmtSessionTiming(int elapsedSecs, int? etaSecs, {required bool finished, required bool paused}) {
  final e = fmtElapsed(elapsedSecs);
  if (finished) return 'Done in $e';
  if (paused) return 'Paused · $e elapsed';
  final rem = fmtEta(etaSecs, finished: false, paused: false);
  return '$e · $rem';
}

String fmtEtaWithStall(
  int? etaSecs, {
  required bool finished,
  required bool paused,
  required String stallStatus,
  required int stallSecs,
}) {
  if (finished) return 'Done';
  if (paused) return 'Paused';
  return switch (stallStatus) {
    'no_seeders' => 'No seeders',
    'no_peers' => 'No peers yet',
    'stalled' => 'Stalled (${fmtElapsed(stallSecs)})',
    'error' => 'Error',
    _ => fmtEta(etaSecs, finished: false, paused: false),
  };
}

(String message, bool isCritical)? stallWarningInfo({
  required String stallStatus,
  required int stallSecs,
  required int liveSeeders,
  String? errorMessage,
}) {
  return switch (stallStatus) {
    'no_seeders' => (
        'No seeders online for ${fmtElapsed(stallSecs)} — this torrent looks dead.',
        true,
      ),
    'no_peers' => (
        'No peers found after ${fmtElapsed(stallSecs)} — wait briefly or remove it.',
        false,
      ),
    'stalled' => (
        'No data received for ${fmtElapsed(stallSecs)} — swarm is stalled.',
        true,
      ),
    'low_seeders' => (
        'Low seeders ($liveSeeders online) — download may be slow.',
        false,
      ),
    'error' => (
        (errorMessage != null && errorMessage.isNotEmpty) ? errorMessage : 'Download hit an error.',
        true,
      ),
    _ => null,
  };
}

String fmtRemainingMinus(int total, int done) {
  final rem = (total - done).clamp(0, total);
  return '-${fmtSize(rem)}';
}
