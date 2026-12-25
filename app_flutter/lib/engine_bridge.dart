import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter/services.dart';

class AppSettings {
  final int themeMode; // 0=Auto, 1=Light, 2=Dark
  final bool soundEffects;
  final bool wifiOnly;
  final bool batterySaver;
  final int batteryThresholdPct;
  final bool thermalGuard;
  final bool autoExportDownloads;

  const AppSettings({
    this.themeMode = 0,
    this.soundEffects = true,
    this.wifiOnly = false,
    this.batterySaver = true,
    this.batteryThresholdPct = 15,
    this.thermalGuard = true,
    this.autoExportDownloads = false,
  });

  AppSettings copyWith({
    int? themeMode,
    bool? soundEffects,
    bool? wifiOnly,
    bool? batterySaver,
    int? batteryThresholdPct,
    bool? thermalGuard,
    bool? autoExportDownloads,
  }) =>
      AppSettings(
        themeMode: themeMode ?? this.themeMode,
        soundEffects: soundEffects ?? this.soundEffects,
        wifiOnly: wifiOnly ?? this.wifiOnly,
        batterySaver: batterySaver ?? this.batterySaver,
        batteryThresholdPct: batteryThresholdPct ?? this.batteryThresholdPct,
        thermalGuard: thermalGuard ?? this.thermalGuard,
        autoExportDownloads: autoExportDownloads ?? this.autoExportDownloads,
      );

  Map<String, dynamic> toMap() => {
        'themeMode': themeMode,
        'soundEffects': soundEffects,
        'wifiOnly': wifiOnly,
        'batterySaver': batterySaver,
        'batteryThresholdPct': batteryThresholdPct,
        'thermalGuard': thermalGuard,
        'autoExportDownloads': autoExportDownloads,
      };

  static AppSettings fromMap(Map<dynamic, dynamic> m) => AppSettings(
        themeMode: (m['themeMode'] as num?)?.toInt() ?? 0,
        soundEffects: (m['soundEffects'] as bool?) ?? true,
        wifiOnly: (m['wifiOnly'] as bool?) ?? false,
        batterySaver: (m['batterySaver'] as bool?) ?? true,
        batteryThresholdPct: (m['batteryThresholdPct'] as num?)?.toInt() ?? 15,
        thermalGuard: (m['thermalGuard'] as bool?) ?? true,
        autoExportDownloads: (m['autoExportDownloads'] as bool?) ?? false,
      );
}

class SessionModel {
  final int id;
  final String name;
  final int totalBytes;
  final int downloadedBytes;
  final int uploadedBytes;
  final double downloadMbps;
  final double uploadMbps;
  final double progressPct;
  final bool finished;
  final String stateLabel;
  final int live;
  final int liveTcp;
  final int liveUtp;
  final int liveSeeders;
  final int connecting;
  final int steals;
  final int avgPieceMs;
  final int elapsedSecs;
  final int? etaSecs;
  final int lastProgressSecs;
  final int stallSecs;
  final String stallStatus;
  final String? errorMessage;

  const SessionModel({
    required this.id,
    required this.name,
    required this.totalBytes,
    required this.downloadedBytes,
    required this.uploadedBytes,
    required this.downloadMbps,
    required this.uploadMbps,
    required this.progressPct,
    required this.finished,
    required this.stateLabel,
    required this.live,
    required this.liveTcp,
    required this.liveUtp,
    required this.liveSeeders,
    required this.connecting,
    required this.steals,
    required this.avgPieceMs,
    this.elapsedSecs = 0,
    this.etaSecs,
    this.lastProgressSecs = 0,
    this.stallSecs = 0,
    this.stallStatus = 'starting',
    this.errorMessage,
  });

  bool get isPaused => stateLabel.toLowerCase().contains('paused');

  static SessionModel fromJson(Map<String, dynamic> j) {
    final rawEta = (j['etaSecs'] as num?)?.toInt();
    final err = (j['errorMessage'] as String?) ?? '';
    return SessionModel(
      id: (j['id'] as num?)?.toInt() ?? 0,
      name: (j['name'] as String?) ?? 'Download',
      totalBytes: (j['totalBytes'] as num?)?.toInt() ?? 0,
      downloadedBytes: (j['downloadedBytes'] as num?)?.toInt() ?? 0,
      uploadedBytes: (j['uploadedBytes'] as num?)?.toInt() ?? 0,
      downloadMbps: (j['downloadMbps'] as num?)?.toDouble() ?? 0.0,
      uploadMbps: (j['uploadMbps'] as num?)?.toDouble() ?? 0.0,
      progressPct: (j['progressPct'] as num?)?.toDouble() ?? 0.0,
      finished: (j['finished'] as bool?) ?? false,
      stateLabel: (j['stateLabel'] as String?) ?? 'Live',
      live: (j['live'] as num?)?.toInt() ?? 0,
      liveTcp: (j['liveTcp'] as num?)?.toInt() ?? 0,
      liveUtp: (j['liveUtp'] as num?)?.toInt() ?? 0,
      liveSeeders: (j['liveSeeders'] as num?)?.toInt() ?? 0,
      connecting: (j['connecting'] as num?)?.toInt() ?? 0,
      steals: (j['steals'] as num?)?.toInt() ?? 0,
      avgPieceMs: (j['avgPieceMs'] as num?)?.toInt() ?? -1,
      elapsedSecs: (j['elapsedSecs'] as num?)?.toInt() ?? 0,
      etaSecs: (rawEta != null && rawEta >= 0) ? rawEta : null,
      lastProgressSecs: (j['lastProgressSecs'] as num?)?.toInt() ?? 0,
      stallSecs: (j['stallSecs'] as num?)?.toInt() ?? 0,
      stallStatus: (j['stallStatus'] as String?) ?? 'starting',
      errorMessage: err.isNotEmpty ? err : null,
    );
  }
}

class SnapshotModel {
  final double totalDownloadMbps;
  final double totalUploadMbps;
  final List<SessionModel> sessions;

  const SnapshotModel({
    this.totalDownloadMbps = 0.0,
    this.totalUploadMbps = 0.0,
    this.sessions = const [],
  });
}

class TorrentFileModel {
  final int index;
  final String path;
  final int length;
  final int downloadedBytes;
  final bool selected;

  const TorrentFileModel({
    required this.index,
    required this.path,
    required this.length,
    required this.downloadedBytes,
    required this.selected,
  });

  double get progressPct => length > 0 ? (downloadedBytes * 100.0 / length).clamp(0.0, 100.0) : 0.0;

  static TorrentFileModel fromJson(Map<String, dynamic> j) => TorrentFileModel(
        index: (j['index'] as num?)?.toInt() ?? 0,
        path: (j['path'] as String?) ?? '',
        length: (j['length'] as num?)?.toInt() ?? 0,
        downloadedBytes: (j['downloadedBytes'] as num?)?.toInt() ?? 0,
        selected: (j['selected'] as bool?) ?? true,
      );
}

class PeerModel {
  final String addr;
  final String client;
  final String kind;
  final String state;
  final int stage; // 0=Seen, 1=Connecting, 2=Connected, 3=Sending, 4=Sharing fast
  final int downloadedBytes;
  final int uploadedBytes;
  final int verifiedPieces;
  final int avgPieceMs;
  final int steals;
  final int errors;

  const PeerModel({
    required this.addr,
    required this.client,
    required this.kind,
    required this.state,
    required this.stage,
    required this.downloadedBytes,
    required this.uploadedBytes,
    required this.verifiedPieces,
    required this.avgPieceMs,
    required this.steals,
    required this.errors,
  });

  String get friendlyStage {
    if (state.toLowerCase().contains('dead')) return 'Disconnected';
    return switch (stage) {
      4 => 'Sharing fast',
      3 => 'Sending',
      2 => 'Connected',
      1 => 'Connecting',
      _ => 'Waiting',
    };
  }

  String get friendlyName {
    final cleaned = client.replaceAll(RegExp(r'[^A-Za-z0-9 ._-]'), '').trim();
    return cleaned.isNotEmpty ? cleaned : 'Sharer';
  }

  static PeerModel fromJson(Map<String, dynamic> j) => PeerModel(
        addr: (j['addr'] as String?) ?? '',
        client: (j['client'] as String?) ?? 'BitTorrent',
        kind: (j['kind'] as String?) ?? 'TCP',
        state: (j['state'] as String?) ?? 'live',
        stage: (j['stage'] as num?)?.toInt() ?? 0,
        downloadedBytes: (j['downloadedBytes'] as num?)?.toInt() ?? 0,
        uploadedBytes: (j['uploadedBytes'] as num?)?.toInt() ?? 0,
        verifiedPieces: (j['verifiedPieces'] as num?)?.toInt() ?? 0,
        avgPieceMs: (j['avgPieceMs'] as num?)?.toInt() ?? 0,
        steals: (j['steals'] as num?)?.toInt() ?? 0,
        errors: (j['errors'] as num?)?.toInt() ?? 0,
      );
}

class PieceMapModel {
  final int totalPieces;
  final int pieceLength;
  final Uint8List haveBytes;
  final Set<int> inflight;

  const PieceMapModel({
    required this.totalPieces,
    required this.pieceLength,
    required this.haveBytes,
    required this.inflight,
  });

  bool hasPiece(int i) {
    final bi = i >> 3;
    final bp = 7 - (i & 7);
    return bi < haveBytes.length && ((haveBytes[bi] >> bp) & 1) == 1;
  }
}

class EngineEventModel {
  final int seq;
  final int tsMs;
  final String level;
  final String tag;
  final String message;

  const EngineEventModel({
    required this.seq,
    required this.tsMs,
    required this.level,
    required this.tag,
    required this.message,
  });

  static EngineEventModel fromJson(Map<String, dynamic> j) => EngineEventModel(
        seq: (j['seq'] as num?)?.toInt() ?? 0,
        tsMs: (j['tsMs'] as num?)?.toInt() ?? 0,
        level: (j['level'] as String?) ?? 'INFO',
        tag: (j['tag'] as String?) ?? 'ENGINE',
        message: (j['message'] as String?) ?? '',
      );
}

class LimitsModel {
  final int maxPeers;
  final int minPipe;
  final int initPipe;
  final int maxPipe;
  final int hashThreads;

  const LimitsModel({
    this.maxPeers = 0,
    this.minPipe = 0,
    this.initPipe = 0,
    this.maxPipe = 0,
    this.hashThreads = 0,
  });
}

class UpdateProgress {
  final String stage; // connecting | downloading | verifying | installing | done | error
  final String message;
  final int bytesDownloaded;
  final int totalBytes;
  final double speedMbps;
  final String shaPrefix;

  const UpdateProgress({
    this.stage = 'connecting',
    this.message = 'Connecting to GitHub Releases…',
    this.bytesDownloaded = 0,
    this.totalBytes = 0,
    this.speedMbps = 0.0,
    this.shaPrefix = '',
  });

  static UpdateProgress fromMap(Map<dynamic, dynamic> m) => UpdateProgress(
        stage: (m['stage'] as String?) ?? 'connecting',
        message: (m['message'] as String?) ?? '',
        bytesDownloaded: (m['bytesDownloaded'] as num?)?.toInt() ?? 0,
        totalBytes: (m['totalBytes'] as num?)?.toInt() ?? 0,
        speedMbps: (m['speedMbps'] as num?)?.toDouble() ?? 0.0,
        shaPrefix: (m['shaPrefix'] as String?) ?? '',
      );
}

class EngineBridge {
  static const _ch = MethodChannel('com.rawtorrent.app/engine');
  static void Function(String)? _onMagnet;
  static void Function(UpdateProgress)? _onUpdateProgress;
  static bool _handlerRegistered = false;

  static void _ensureHandler() {
    if (_handlerRegistered) return;
    _handlerRegistered = true;
    _ch.setMethodCallHandler((call) async {
      if (call.method == 'onMagnetLink' && call.arguments is String) {
        _onMagnet?.call(call.arguments as String);
      } else if (call.method == 'onUpdateProgress' && call.arguments is Map) {
        _onUpdateProgress?.call(UpdateProgress.fromMap(call.arguments as Map));
      }
    });
  }

  static void setMagnetListener(void Function(String) onMagnet) {
    _onMagnet = onMagnet;
    _ensureHandler();
  }

  static void setUpdateProgressListener(void Function(UpdateProgress) onProgress) {
    _onUpdateProgress = onProgress;
    _ensureHandler();
  }

  static Future<Map<String, dynamic>> init() async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('init');
    return Map<String, dynamic>.from(res ?? {});
  }

  static Future<AppSettings> loadPrefs() async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('loadPrefs');
    return AppSettings.fromMap(res ?? {});
  }

  static Future<void> savePrefs(AppSettings s) async {
    await _ch.invokeMethod('savePrefs', s.toMap());
  }

  static Future<SnapshotModel> snapshot() async {
    final raw = await _ch.invokeMethod<String>('snapshot') ?? '{}';
    final root = jsonDecode(raw) as Map<String, dynamic>;
    final list = (root['sessions'] as List<dynamic>? ?? [])
        .map((e) => SessionModel.fromJson(e as Map<String, dynamic>))
        .toList();
    return SnapshotModel(
      totalDownloadMbps: (root['totalDownloadMbps'] as num?)?.toDouble() ?? 0.0,
      totalUploadMbps: (root['totalUploadMbps'] as num?)?.toDouble() ?? 0.0,
      sessions: list,
    );
  }

  static Future<List<TorrentFileModel>> files(int id) async {
    final raw = await _ch.invokeMethod<String>('files', {'id': id}) ?? '[]';
    final arr = jsonDecode(raw) as List<dynamic>;
    return arr.map((e) => TorrentFileModel.fromJson(e as Map<String, dynamic>)).toList();
  }

  static Future<(bool, String)> setSelectedFiles(int id, List<int> indices) async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('setSelectedFiles', {'id': id, 'indices': indices}) ?? {};
    return ((res['ok'] as bool?) ?? false, (res['error'] as String?) ?? '');
  }

  static Future<List<PeerModel>> peers(int id, {bool includeAll = true}) async {
    final raw = await _ch.invokeMethod<String>('peers', {'id': id, 'includeAll': includeAll}) ?? '[]';
    final arr = jsonDecode(raw) as List<dynamic>;
    return arr.map((e) => PeerModel.fromJson(e as Map<String, dynamic>)).toList();
  }

  static Future<PieceMapModel?> pieceMap(int id) async {
    final map = await _ch.invokeMethod<Map<dynamic, dynamic>>('pieceMapBytes', {'id': id});
    if (map == null) return null;
    final inflightRaw = map['inflight'];
    final inflight = <int>{};
    if (inflightRaw is Int32List) {
      inflight.addAll(inflightRaw);
    } else if (inflightRaw is List) {
      for (final x in inflightRaw) {
        if (x is num) inflight.add(x.toInt());
      }
    }
    return PieceMapModel(
      totalPieces: (map['totalPieces'] as num?)?.toInt() ?? 0,
      pieceLength: (map['pieceLength'] as num?)?.toInt() ?? 0,
      haveBytes: (map['haveBytes'] as Uint8List?) ?? Uint8List(0),
      inflight: inflight,
    );
  }

  static Future<List<EngineEventModel>> events(int sinceSeq) async {
    final raw = await _ch.invokeMethod<String>('events', {'sinceSeq': sinceSeq}) ?? '[]';
    final arr = jsonDecode(raw) as List<dynamic>;
    return arr.map((e) => EngineEventModel.fromJson(e as Map<String, dynamic>)).toList();
  }

  static Future<LimitsModel> limits() async {
    final m = await _ch.invokeMethod<Map<dynamic, dynamic>>('limits') ?? {};
    return LimitsModel(
      maxPeers: (m['maxPeers'] as num?)?.toInt() ?? 0,
      minPipe: (m['minPipe'] as num?)?.toInt() ?? 0,
      initPipe: (m['initPipe'] as num?)?.toInt() ?? 0,
      maxPipe: (m['maxPipe'] as num?)?.toInt() ?? 0,
      hashThreads: (m['hashThreads'] as num?)?.toInt() ?? 0,
    );
  }

  static Future<(int, String)> addMagnet(String uri) async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('addMagnet', {'uri': uri}) ?? {};
    return ((res['id'] as num?)?.toInt() ?? -1, (res['error'] as String?) ?? '');
  }

  static Future<(int, String)> addTorrentBytes(Uint8List bytes) async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('addTorrentBytes', {'bytes': bytes}) ?? {};
    return ((res['id'] as num?)?.toInt() ?? -1, (res['error'] as String?) ?? '');
  }

  static Future<(bool cancelled, int id, String error)> pickTorrent() async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('pickTorrent') ?? {};
    if (res['cancelled'] == true) return (true, -1, '');
    return (false, (res['id'] as num?)?.toInt() ?? -1, (res['error'] as String?) ?? '');
  }

  static Future<bool> pause(int id) async => (await _ch.invokeMethod<bool>('pause', {'id': id})) ?? false;
  static Future<bool> resume(int id) async => (await _ch.invokeMethod<bool>('resume', {'id': id})) ?? false;
  static Future<int> pauseAll() async => (await _ch.invokeMethod<int>('pauseAll')) ?? 0;
  static Future<int> resumeAll() async => (await _ch.invokeMethod<int>('resumeAll')) ?? 0;
  static Future<bool> remove(int id, {required bool deleteFiles}) async =>
      (await _ch.invokeMethod<bool>('remove', {'id': id, 'deleteFiles': deleteFiles})) ?? false;

  static Future<(bool, String)> exportFile(String name) async {
    final res = await _ch.invokeMethod<Map<dynamic, dynamic>>('export', {'name': name}) ?? {};
    return ((res['ok'] as bool?) ?? false, (res['message'] as String?) ?? '');
  }

  static Future<String> getClipboard() async => (await _ch.invokeMethod<String>('getClipboard')) ?? '';
  static Future<void> moveToBackground() async => await _ch.invokeMethod('moveToBackground');

  static Future<void> playSound(String kind) async {
    try {
      await _ch.invokeMethod('playSound', {'kind': kind});
    } catch (_) {}
  }

  static Future<bool> playNarration(int act) async {
    try {
      return (await _ch.invokeMethod<bool>('playNarration', {'act': act})) ?? false;
    } catch (_) {
      return false;
    }
  }

  static Future<void> stopNarration() async {
    try {
      await _ch.invokeMethod('stopNarration');
    } catch (_) {}
  }

  /// Downloads, verifies SHA-256 + ZIP magic bytes, and launches the native
  /// Android Package Installer directly via FileProvider (zero browser redirect).
  static Future<(bool ok, String message)> downloadAndInstallUpdate(String apkUrl, String shaUrl) async {
    try {
      final res = await _ch.invokeMethod<Map<dynamic, dynamic>>(
        'downloadAndInstallUpdate',
        {'apkUrl': apkUrl, 'shaUrl': shaUrl},
      );
      final ok = (res?['ok'] as bool?) ?? false;
      final msg = ok
          ? ((res?['message'] as String?) ?? 'Update ready.')
          : ((res?['error'] as String?) ?? 'Update failed safely.');
      return (ok, msg);
    } catch (e) {
      return (false, 'Update failed safely: $e');
    }
  }

  /// Destroys the Flutter Activity / Dart VM / GPU surface completely while
  /// `TorrentForegroundService` keeps `librawtorrent_core.so` running at max speed.
  static Future<void> enterUiOffMode() async {
    await _ch.invokeMethod('enterUiOffMode');
  }
}
