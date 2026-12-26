import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../engine_bridge.dart';
import 'apple_components.dart';
import 'apple_theme.dart';

enum HealthStatus { healthy, webSeed, lowPeers, dead, unknown }

extension HealthStatusX on HealthStatus {
  String get label => switch (this) {
        HealthStatus.healthy => 'Healthy',
        HealthStatus.webSeed => 'Web-Seed',
        HealthStatus.lowPeers => 'Low Peers',
        HealthStatus.dead => 'Dead',
        HealthStatus.unknown => 'Unverified',
      };

  double get gate => switch (this) {
        HealthStatus.healthy => 1.00,
        HealthStatus.webSeed => 0.94,
        HealthStatus.unknown => 0.72,
        HealthStatus.lowPeers => 0.62,
        HealthStatus.dead => 0.08,
      };

  Color get color => switch (this) {
        HealthStatus.healthy => const Color(0xFF30D158),
        HealthStatus.webSeed => const Color(0xFF0A84FF),
        HealthStatus.lowPeers => const Color(0xFFFF9F0A),
        HealthStatus.dead => const Color(0xFFFF453A),
        HealthStatus.unknown => const Color(0xFF8E8E93),
      };
}

enum SortMode { bestMatch, mostSeeders, largestSize, smallestSize, mostDownloaded }

extension SortModeX on SortMode {
  String get label => switch (this) {
        SortMode.bestMatch => 'Best Match',
        SortMode.mostSeeders => 'Most Seeders',
        SortMode.largestSize => 'Largest',
        SortMode.smallestSize => 'Smallest',
        SortMode.mostDownloaded => 'Most Popular',
      };
}

enum QueryIntent {
  llmOrModel,
  dataset,
  book,
  videoOrMovie,
  audio,
  softwareOrOs,
  general,
}

extension QueryIntentX on QueryIntent {
  String get label => switch (this) {
        QueryIntent.llmOrModel => 'AI / Model',
        QueryIntent.dataset => 'Dataset',
        QueryIntent.book => 'Book / Paper',
        QueryIntent.videoOrMovie => 'Video',
        QueryIntent.audio => 'Audio',
        QueryIntent.softwareOrOs => 'OS / Software',
        QueryIntent.general => 'General',
      };
}

class DiscoverItem {
  final String id;
  final String title;
  final String subtitle;
  final String fullDescription;
  final String category;
  final String? torrentUrl;
  final String? infoHash;
  final String? thumbnailUrl;
  final String creator;
  final String year;
  final int seeders;
  final int leechers;
  final HealthStatus health;
  final int sizeBytes;
  final String sizeLabel;
  final int downloads;
  final int score;
  final String source;
  final List<String> formatTags;
  final List<String> warnings;

  const DiscoverItem({
    required this.id,
    required this.title,
    required this.subtitle,
    this.fullDescription = '',
    required this.category,
    this.torrentUrl,
    this.infoHash,
    this.thumbnailUrl,
    this.creator = '',
    this.year = '',
    this.seeders = 0,
    this.leechers = 0,
    this.health = HealthStatus.unknown,
    this.sizeBytes = 0,
    this.sizeLabel = '',
    this.downloads = 0,
    this.score = 50,
    this.source = '',
    this.formatTags = const [],
    this.warnings = const [],
  });
}

class SearchBatch {
  final List<DiscoverItem> items;
  final int academicMatches;
  final int archiveTotal;
  final int archiveLoaded;
  final QueryIntent detectedIntent;
  final int filteredAdult;
  final String? archiveError;
  const SearchBatch({
    required this.items,
    required this.academicMatches,
    required this.archiveTotal,
    required this.archiveLoaded,
    this.detectedIntent = QueryIntent.general,
    this.filteredAdult = 0,
    this.archiveError,
  });
}

class _AcademicEntry {
  final String title;
  final String category;
  final String displayCategory;
  final String infoHash;
  final String description;
  final int sizeBytes;
  final String titleLc;
  final String descLc;

  const _AcademicEntry({
    required this.title,
    required this.category,
    required this.displayCategory,
    required this.infoHash,
    required this.description,
    required this.sizeBytes,
    required this.titleLc,
    required this.descLc,
  });
}

const _curatedCatalog = <DiscoverItem>[
  DiscoverItem(
    id: 'ubuntu-24.04.4-desktop-amd64.iso',
    title: 'Ubuntu 24.04.4 LTS Desktop',
    subtitle: 'Official Canonical Linux ISO (amd64) · High-speed swarm',
    fullDescription: 'Official Ubuntu 24.04.4 LTS Desktop 64-bit ISO hosted directly by Canonical.',
    category: 'Linux ISOs',
    torrentUrl: 'https://releases.ubuntu.com/24.04/ubuntu-24.04.4-desktop-amd64.iso.torrent',
    creator: 'Canonical',
    year: '2025',
    health: HealthStatus.webSeed,
    sizeBytes: 6335076352,
    sizeLabel: '5.9 GB',
    score: 96,
    source: 'Official',
  ),
  DiscoverItem(
    id: 'debian-13.8.0-amd64-netinst.iso',
    title: 'Debian 13.8 Netinst',
    subtitle: 'Official Debian stable Linux installer (amd64)',
    fullDescription: 'Official minimal network installer for Debian 13.8 Trixie.',
    category: 'Linux ISOs',
    torrentUrl: 'https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-13.8.0-amd64-netinst.iso.torrent',
    creator: 'Debian Project',
    year: '2025',
    health: HealthStatus.webSeed,
    sizeBytes: 661651456,
    sizeLabel: '631 MB',
    score: 95,
    source: 'Official',
  ),
  DiscoverItem(
    id: 'BigBuckBunny_328',
    title: 'Big Buck Bunny (Blender)',
    subtitle: 'Open-source animated short film · Creative Commons',
    fullDescription: 'Blender Foundation open animated film with built-in Archive.org web-seeds.',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/BigBuckBunny_328/BigBuckBunny_328_archive.torrent',
    thumbnailUrl: 'https://archive.org/services/img/BigBuckBunny_328',
    creator: 'Blender Foundation',
    year: '2008',
    health: HealthStatus.webSeed,
    sizeLabel: 'Archive',
    score: 92,
    source: 'Archive',
  ),
  DiscoverItem(
    id: 'Sintel',
    title: 'Sintel (Blender Open Movie)',
    subtitle: 'Open-source fantasy short · Creative Commons BY 3.0',
    fullDescription: 'Blender Foundation fantasy short film with built-in Archive.org web-seeds.',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/Sintel/Sintel_archive.torrent',
    thumbnailUrl: 'https://archive.org/services/img/Sintel',
    creator: 'Blender Foundation',
    year: '2010',
    health: HealthStatus.webSeed,
    sizeLabel: 'Archive',
    score: 91,
    source: 'Archive',
  ),
  DiscoverItem(
    id: 'TearsOfSteel',
    title: 'Tears of Steel (Blender)',
    subtitle: 'Open-source sci-fi short · Creative Commons BY 3.0',
    fullDescription: 'Live-action & CGI open sci-fi film by Blender Foundation.',
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/TearsOfSteel/TearsOfSteel_archive.torrent',
    thumbnailUrl: 'https://archive.org/services/img/TearsOfSteel',
    creator: 'Blender Foundation',
    year: '2012',
    health: HealthStatus.webSeed,
    sizeLabel: 'Archive',
    score: 90,
    source: 'Archive',
  ),
  DiscoverItem(
    id: 'ElephantsDream',
    title: 'Elephants Dream (Blender)',
    subtitle: 'First open-source animated movie · Creative Commons BY',
    fullDescription: "The world's first open-source CGI short film by Blender Foundation.",
    category: 'Open Movies',
    torrentUrl: 'https://archive.org/download/ElephantsDream/ElephantsDream_archive.torrent',
    thumbnailUrl: 'https://archive.org/services/img/ElephantsDream',
    creator: 'Blender Foundation',
    year: '2006',
    health: HealthStatus.webSeed,
    sizeLabel: 'Archive',
    score: 88,
    source: 'Archive',
  ),
];

String _fmtBytes(int? bytes) {
  if (bytes == null || bytes <= 0) return '';
  const tb = 1024 * 1024 * 1024 * 1024;
  const gb = 1024 * 1024 * 1024;
  const mb = 1024 * 1024;
  if (bytes >= tb) return '${(bytes / tb).toStringAsFixed(2)} TB';
  if (bytes >= gb) return '${(bytes / gb).toStringAsFixed(1)} GB';
  if (bytes >= mb) return '${(bytes / mb).toStringAsFixed(0)} MB';
  return '${(bytes / 1024).toStringAsFixed(0)} KB';
}

String _unescapeXml(String s) => s
    .replaceAll('&amp;', '&')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&apos;', "'")
    .replaceAll('&#39;', "'");

String _cleanText(String raw) => _unescapeXml(raw.replaceAll(RegExp(r'<[^>]*>'), ' '))
    .replaceAll(RegExp(r'\s+'), ' ')
    .trim();

bool _containsWord(String hay, String needle) {
  if (needle.isEmpty) return false;
  var start = 0;
  while (true) {
    final pos = hay.indexOf(needle, start);
    if (pos < 0) return false;
    final end = pos + needle.length;
    final leftOk = pos == 0 || !RegExp(r'[a-z0-9]').hasMatch(hay[pos - 1]);
    final rightOk = end == hay.length || !RegExp(r'[a-z0-9]').hasMatch(hay[end]);
    if (leftOk && rightOk) return true;
    start = pos + 1;
  }
}

bool _isExplicitContent(String title, String desc, String subjects, String collections) {
  final hay = '$title $desc $subjects $collections'.toLowerCase();
  const brandKeys = [
    'pornhub', 'xvideos', 'xhamster', 'brazzers', 'onlyfans', 'redtube',
    'youporn', 'chaturbate', 'stripchat', 'camsoda', 'xnxx', 'pornography',
    'hentai', 'bangbros', 'naughtyamerica', 'realitykings', 'hardcore porn',
    'sex tape',
  ];
  if (brandKeys.any(hay.contains)) return true;
  const wordFlags = ['porn', 'nsfw', 'xxx', 'erotica', 'adult video'];
  if (wordFlags.any((w) => _containsWord(hay, w))) return true;
  final colLc = collections.toLowerCase();
  return const ['adult', 'nsfw', 'erotica', 'porn'].any((c) => _containsWord(colLc, c));
}

String _cleanDescriptionText(String raw) {
  final stripped = _cleanText(raw);
  if (stripped.isEmpty) return stripped;
  const spamMarkers = [
    'hellofresh.com', 'squarespace.com', 'nordvpn.com', 'raid shadow legends',
    'manscaped.com', 'expressvpn.com', 'surfshark.com', 'audible.com/',
    'brilliant.org/', 'skillshare.com/', 'use code ', 'promo code ',
    'first box ships free', '50% off', '60% off',
    'click the link in the description', 'this video is sponsored by', 'sponsored by ',
  ];
  final kept = <String>[];
  var start = 0;
  for (var i = 0; i < stripped.length; i++) {
    final ch = stripped[i];
    final nextBoundary = i + 1 == stripped.length || stripped[i + 1].trim().isEmpty;
    final isEnd = (ch == '.' || ch == '!' || ch == '?') && nextBoundary;
    if (isEnd || i + 1 == stripped.length) {
      final part = stripped.substring(start, i + 1).trim();
      start = i + 1;
      if (part.isEmpty) continue;
      final low = part.toLowerCase();
      final isSpam = spamMarkers.any(low.contains) ||
          (low.startsWith('go to http') && (low.contains('off') || low.contains('code')));
      if (!isSpam) kept.add(part);
    }
  }
  return kept.join(' ').trim();
}

String _escapeLuceneToken(String raw) {
  var t = raw.trim();
  while (t.startsWith('-')) {
    t = t.substring(1);
  }
  if (t.isEmpty) return '';
  final up = t.toUpperCase();
  if (up == 'AND' || up == 'OR' || up == 'NOT' || up == 'TO') return '"$t"';
  return t;
}

double wilsonLowerBound(int seeders, int leechers) {
  final n = (seeders + leechers).toDouble();
  if (n <= 0) return 0.0;
  const z = 1.645;
  const z2 = z * z;
  final p = seeders / n;
  final denom = 1.0 + z2 / n;
  final center = p + z2 / (2.0 * n);
  final margin = z * math.sqrt((p * (1.0 - p) + z2 / (4.0 * n)) / n);
  return ((center - margin) / denom).clamp(0.0, 1.0);
}

double relevanceScore(String queryLc, String titleLc, String descLc) {
  final q = queryLc.trim();
  if (q.isEmpty) return 0.5;
  if (titleLc.contains(q)) return 1.0;
  final tokens = q.split(RegExp(r'\s+')).where((t) => t.isNotEmpty).toList();
  if (tokens.isEmpty) return 0.5;
  var titleHits = 0;
  var allHits = 0;
  for (final t in tokens) {
    if (titleLc.contains(t)) titleHits++;
    if (titleLc.contains(t) || descLc.contains(t)) allHits++;
  }
  final total = tokens.length;
  if (titleHits == total) return 0.88;
  if (allHits == total) return 0.68;
  return (0.75 * (titleHits / total) + 0.25 * (allHits / total)).clamp(0.0, 1.0);
}

QueryIntent classifyQueryIntent(String query, String categoryFilter) {
  switch (categoryFilter) {
    case 'LLMs & AI':
      return QueryIntent.llmOrModel;
    case 'Datasets':
      return QueryIntent.dataset;
    case 'Courses':
      return QueryIntent.videoOrMovie;
    case 'Books':
      return QueryIntent.book;
    case 'Open Movies':
      return QueryIntent.videoOrMovie;
    case 'Audio':
      return QueryIntent.audio;
    case 'Linux ISOs':
    case 'Software':
      return QueryIntent.softwareOrOs;
  }
  final q = query.toLowerCase();
  bool hasWord(List<String> keys) => keys.any((k) => _containsWord(q, k));
  if (q.contains('stable diffusion') ||
      q.contains('phi-2') ||
      q.contains('phi-3') ||
      q.contains('phi-4') ||
      hasWord([
        'gguf', 'llm', 'llama', 'qwen', 'gemma', 'mistral', 'mixtral', 'deepseek',
        'lora', 'safetensors', 'whisper', 'flux', 'weights',
        '7b', '8b', '14b', '30b', '32b', '70b', 'q4_k_m', 'q4_k_s', 'q5_k_m', 'q6_k', 'q8_0',
        'fp16', 'bf16', 'model', 'gpt', 'bert',
      ])) {
    return QueryIntent.llmOrModel;
  }
  if (hasWord(['dataset', 'corpus', 'mnist', 'coco', 'imagenet', 'parquet', 'jsonl', 'csv', 'benchmark'])) {
    return QueryIntent.dataset;
  }
  if (hasWord(['iso', 'linux', 'ubuntu', 'debian', 'fedora', 'arch', 'kali', 'mint', 'installer'])) {
    return QueryIntent.softwareOrOs;
  }
  if (hasWord(['book', 'ebook', 'pdf', 'epub', 'paper', 'arxiv', 'textbook', 'guide', 'manual'])) {
    return QueryIntent.book;
  }
  if (hasWord(['audiobook', 'podcast', 'flac', 'mp3', 'album', 'audio', 'music'])) {
    return QueryIntent.audio;
  }
  if (hasWord(['movie', 'film', '4k', '1080p', '720p', 'video', 'documentary', 'lecture', 'course', 'courses'])) {
    return QueryIntent.videoOrMovie;
  }
  return QueryIntent.general;
}

List<String> extractFormatTags(String title, String desc) {
  final hay = '$title $desc'.toLowerCase();
  final tags = <String>[];
  const map = [
    ('gguf', 'GGUF'), ('safetensors', 'safetensors'), ('lora', 'LoRA'),
    ('q4_k_m', 'Q4_K_M'), ('q4_k_s', 'Q4_K_S'), ('q5_k_m', 'Q5_K_M'),
    ('q6_k', 'Q6_K'), ('q8_0', 'Q8_0'),
    ('f16', 'FP16'), ('fp16', 'FP16'), ('bf16', 'BF16'),
    ('iso', 'ISO'), ('pdf', 'PDF'), ('epub', 'EPUB'),
    ('flac', 'FLAC'), ('mp3', 'MP3'), ('parquet', 'Parquet'),
    ('jsonl', 'JSONL'), ('csv', 'CSV'), ('4k', '4K'),
    ('1080p', '1080p'), ('sha-256', 'SHA-256'),
  ];
  for (final (pat, label) in map) {
    final hit = pat == 'sha-256' ? hay.contains(pat) : _containsWord(hay, pat);
    if (hit && !tags.contains(label)) {
      tags.add(label);
      if (tags.length >= 4) break;
    }
  }
  return tags;
}

(List<String>, double) inspectItemSafety({
  required QueryIntent intent,
  required String title,
  required String desc,
  required String category,
  required int sizeBytes,
  required HealthStatus health,
}) {
  final warnings = <String>[];
  var mult = 1.0;
  final hay = '$title $desc'.toLowerCase();

  if (hay.contains('does not work') ||
      hay.contains("doesn't work") ||
      hay.contains('broken model') ||
      hay.contains('do not use') ||
      hay.contains('deprecated') ||
      hay.contains('corrupted')) {
    warnings.add('Author note: broken or deprecated');
    mult *= 0.45;
  }

  final wrongType = switch (intent) {
    QueryIntent.llmOrModel => category != 'LLMs & AI' &&
        category != 'Datasets' &&
        !_containsWord(hay, 'gguf') &&
        !_containsWord(hay, 'safetensors') &&
        !_containsWord(hay, 'lora') &&
        !_containsWord(hay, 'model'),
    QueryIntent.softwareOrOs =>
      category != 'Linux ISOs' && category != 'Software' && !_containsWord(hay, 'iso'),
    QueryIntent.dataset => category != 'Datasets' && category != 'LLMs & AI' && category != 'Courses',
    QueryIntent.book =>
      category != 'Books' && category != 'Courses' && !_containsWord(hay, 'pdf') && !_containsWord(hay, 'epub'),
    QueryIntent.audio => category != 'Audio',
    QueryIntent.videoOrMovie => category != 'Open Movies' && category != 'Courses',
    QueryIntent.general => false,
  };
  if (wrongType) {
    warnings.add('Likely wrong file type');
    mult *= 0.22;
  }

  if (sizeBytes > 0) {
    final tinyLlm = intent == QueryIntent.llmOrModel &&
        !hay.contains('lora') &&
        !hay.contains('adapter') &&
        (hay.contains('7b') || hay.contains('8b') || hay.contains('14b') || hay.contains('30b') || hay.contains('70b') || hay.contains('gguf')) &&
        sizeBytes < 500 * 1024 * 1024;
    final tinyIso = intent == QueryIntent.softwareOrOs &&
        hay.contains('iso') &&
        sizeBytes < 200 * 1024 * 1024;
    final tinyMovie = intent == QueryIntent.videoOrMovie &&
        (hay.contains('1080p') || hay.contains('4k')) &&
        sizeBytes < 100 * 1024 * 1024;
    if (tinyLlm || tinyIso || tinyMovie) {
      warnings.add('Suspiciously small file size');
      mult *= 0.30;
    }
  }

  if (health == HealthStatus.dead) {
    warnings.add('Dead swarm (0 seeders)');
  }
  return (warnings, mult);
}

int computeHealthScore({
  required String queryLc,
  required String title,
  required String desc,
  required int seeders,
  required int leechers,
  required int downloads,
  required HealthStatus health,
}) {
  final rel = relevanceScore(queryLc, title.toLowerCase(), desc.toLowerCase());
  final avail = switch (health) {
    HealthStatus.webSeed => 0.85,
    HealthStatus.unknown => 0.45,
    _ => (math.log(1 + seeders) / math.log(51)).clamp(0.0, 1.0),
  };
  final stability = switch (health) {
    HealthStatus.webSeed => 0.90,
    HealthStatus.unknown => 0.40,
    _ => wilsonLowerBound(seeders, leechers),
  };
  final pop = (math.log(1 + downloads) / math.log(50001)).clamp(0.0, 1.0);
  final raw = health.gate * (0.42 * rel + 0.30 * avail + 0.16 * stability + 0.12 * pop);
  return (raw * 100).round().clamp(1, 100);
}

List<DiscoverItem> sortDiscoverItems(List<DiscoverItem> input, SortMode mode) {
  final list = List<DiscoverItem>.from(input);
  list.sort((a, b) => switch (mode) {
        SortMode.bestMatch => b.score != a.score
            ? b.score.compareTo(a.score)
            : (b.seeders != a.seeders ? b.seeders.compareTo(a.seeders) : b.downloads.compareTo(a.downloads)),
        SortMode.mostSeeders => _compareBySeeders(a, b),
        SortMode.largestSize => b.sizeBytes != a.sizeBytes
            ? b.sizeBytes.compareTo(a.sizeBytes)
            : b.score.compareTo(a.score),
        SortMode.smallestSize => _compareSmallest(a, b),
        SortMode.mostDownloaded => b.downloads != a.downloads
            ? b.downloads.compareTo(a.downloads)
            : b.score.compareTo(a.score),
      });
  return list;
}

int _compareBySeeders(DiscoverItem a, DiscoverItem b) {
  int tier(DiscoverItem i) => switch (i.health) {
        HealthStatus.healthy => 4,
        HealthStatus.lowPeers => 3,
        HealthStatus.webSeed => 2,
        HealthStatus.unknown => 1,
        HealthStatus.dead => 0,
      };
  final ta = tier(a);
  final tb = tier(b);
  if (tb != ta) return tb.compareTo(ta);
  if (b.seeders != a.seeders) return b.seeders.compareTo(a.seeders);
  return b.downloads.compareTo(a.downloads);
}

int _compareSmallest(DiscoverItem a, DiscoverItem b) {
  final sa = a.sizeBytes == 0 ? 1 << 62 : a.sizeBytes;
  final sb = b.sizeBytes == 0 ? 1 << 62 : b.sizeBytes;
  if (sa != sb) return sa.compareTo(sb);
  return b.score.compareTo(a.score);
}

/// Multi-source open-data & public-domain torrent search engine (ZERO piracy indexers, ZERO result cap):
/// 1. Full Academic Torrents XML catalog (3,764+ LLMs, GGUFs, datasets, papers & courses, cached 12h)
/// 2. Live BEP-15 UDP tracker scraper (`tracker.opentrackr.org:1337`, `open.demonii.com:1337`)
/// 3. Internet Archive paginated search (`rows=100` + Load More) with real cover thumbnails
class TorrentSearchService {
  static const _academicDbUrl = 'https://academictorrents.com/database.xml';
  static const _academicScrapeUrl = 'https://academictorrents.com/scrape.php';
  static const _archivePageSize = 100;
  static const _scrapeHosts = [
    ('tracker.opentrackr.org', 1337),
    ('open.demonii.com', 1337),
    ('exodus.desync.com', 6969),
  ];
  static const _llmKeywords = [
    'gguf', 'llm', 'llama', 'qwen', 'gemma', 'mistral', 'mixtral', 'deepseek',
    'lora', 'safetensors', 'stable diffusion', 'whisper', 'transformer', 'gpt',
    'bert', 'weights', 'checkpoint', 'model', 'neural', 'falcon', 'phi-', 'embedding',
  ];

  static List<_AcademicEntry>? _academicCache;
  static DateTime? _academicFetchedAt;

  static Future<List<_AcademicEntry>> _loadAcademicIndex() async {
    if (_academicCache != null &&
        _academicFetchedAt != null &&
        DateTime.now().difference(_academicFetchedAt!).inHours < 12) {
      return _academicCache!;
    }
    final cacheFile = File('${Directory.systemTemp.path}/rawtorrent_academic_db.xml');
    String? xml;
    try {
      if (cacheFile.existsSync()) {
        final age = DateTime.now().difference(cacheFile.lastModifiedSync());
        if (age.inHours < 12) {
          xml = cacheFile.readAsStringSync();
        }
      }
    } catch (_) {}

    if (xml == null || xml.isEmpty) {
      final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
      try {
        final req = await client.getUrl(Uri.parse(_academicDbUrl));
        req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
        final res = await req.close().timeout(const Duration(seconds: 20));
        if (res.statusCode == 200) {
          final body = await res.transform(utf8.decoder).join();
          if (body.contains('<item>')) {
            xml = body;
            try {
              cacheFile.writeAsStringSync(body);
            } catch (_) {}
          }
        }
      } catch (_) {
        try {
          if (cacheFile.existsSync()) xml = cacheFile.readAsStringSync();
        } catch (_) {}
      } finally {
        client.close(force: true);
      }
    }

    if (xml == null || xml.isEmpty) return const [];
    final entries = _parseAcademicXml(xml);
    if (entries.isNotEmpty) {
      _academicCache = entries;
      _academicFetchedAt = DateTime.now();
    }
    return entries;
  }

  static String? _tag(String block, String tag) {
    final open = '<$tag>';
    final close = '</$tag>';
    final i = block.indexOf(open);
    if (i < 0) return null;
    final start = i + open.length;
    final end = block.indexOf(close, start);
    if (end < 0) return null;
    var inner = block.substring(start, end).trim();
    if (inner.startsWith('<![CDATA[')) {
      inner = inner.substring(9);
      if (inner.endsWith(']]>')) inner = inner.substring(0, inner.length - 3);
    }
    return inner;
  }

  static List<_AcademicEntry> _parseAcademicXml(String xml) {
    final out = <_AcademicEntry>[];
    var cursor = 0;
    while (true) {
      final s = xml.indexOf('<item>', cursor);
      if (s < 0) break;
      final e = xml.indexOf('</item>', s + 6);
      if (e < 0) break;
      final block = xml.substring(s + 6, e);
      cursor = e + 7;

      final hash = (_tag(block, 'infohash') ?? '').trim().toLowerCase();
      if (hash.length != 40 || !RegExp(r'^[0-9a-f]{40}$').hasMatch(hash)) continue;
      final title = _cleanText(_tag(block, 'title') ?? '');
      if (title.isEmpty) continue;
      final category = _cleanText(_tag(block, 'category') ?? 'Dataset');
      final desc = _cleanText(_tag(block, 'description') ?? '');
      final sizeBytes = int.tryParse((_tag(block, 'size') ?? '0').trim()) ?? 0;
      final titleLc = title.toLowerCase();
      final descLc = desc.toLowerCase();
      final isAi = titleLc.contains('stable diffusion') ||
          descLc.contains('stable diffusion') ||
          titleLc.contains('phi-3') ||
          _llmKeywords.any((k) => _containsWord(titleLc, k) || _containsWord(descLc, k));
      final displayCat = isAi
          ? 'LLMs & AI'
          : (category.toLowerCase() == 'paper'
              ? 'Books'
              : (category.toLowerCase() == 'course' ? 'Courses' : 'Datasets'));

      out.add(_AcademicEntry(
        title: title,
        category: category,
        displayCategory: displayCat,
        infoHash: hash,
        description: desc,
        sizeBytes: sizeBytes,
        titleLc: titleLc,
        descLc: descLc,
      ));
    }
    return out;
  }

  static Uint8List? _hexTo20(String hex) {
    if (hex.length != 40) return null;
    final out = Uint8List(20);
    for (var i = 0; i < 20; i++) {
      final v = int.tryParse(hex.substring(i * 2, i * 2 + 2), radix: 16);
      if (v == null) return null;
      out[i] = v;
    }
    return out;
  }

  static Future<Map<String, (int, int, int)>> _scrapeTracker(
    String host,
    int port,
    List<String> hashes,
  ) async {
    final result = <String, (int, int, int)>{};
    RawDatagramSocket? sock;
    StreamSubscription<RawSocketEvent>? sub;
    try {
      final addrs = await InternetAddress.lookup(host).timeout(const Duration(seconds: 2));
      final target = addrs.where((a) => a.type == InternetAddressType.IPv4).firstOrNull;
      if (target == null) return result;
      sock = await RawDatagramSocket.bind(InternetAddress.anyIPv4, 0);

      // Single-subscription socket: attach ONE listener and buffer incoming packets.
      final packetQueue = <Uint8List>[];
      Completer<Uint8List?>? waiter;
      sub = sock.listen((ev) {
        if (ev == RawSocketEvent.read) {
          final dg = sock?.receive();
          if (dg != null) {
            final w = waiter;
            if (w != null && !w.isCompleted) {
              waiter = null;
              w.complete(dg.data);
            } else {
              packetQueue.add(dg.data);
            }
          }
        }
      });

      Future<Uint8List?> waitPacket(Duration timeout) async {
        if (packetQueue.isNotEmpty) return packetQueue.removeAt(0);
        final c = Completer<Uint8List?>();
        waiter = c;
        final timer = Timer(timeout, () {
          if (identical(waiter, c)) waiter = null;
          if (!c.isCompleted) c.complete(null);
        });
        final data = await c.future;
        timer.cancel();
        return data;
      }

      final rng = math.Random.secure();
      final connTx = rng.nextInt(0x7FFFFFFF) | 1;

      // BEP-15 connect
      final connReq = ByteData(16)
        ..setUint64(0, 0x41727101980)
        ..setUint32(8, 0)
        ..setUint32(12, connTx);
      sock.send(connReq.buffer.asUint8List(), target, port);
      final connResp = await waitPacket(const Duration(milliseconds: 1600));
      if (connResp == null || connResp.length < 16) return result;
      final cbd = ByteData.sublistView(connResp);
      if (cbd.getUint32(0) != 0 || cbd.getUint32(4) != connTx) return result;
      final connId = connResp.sublist(8, 16);

      var tx = (connTx + 1) & 0x7FFFFFFF;
      for (var off = 0; off < hashes.length; off += 74) {
        final chunk = hashes.sublist(off, math.min(off + 74, hashes.length));
        final valid = <String>[];
        final reqTx = tx;
        tx = (tx + 1) & 0x7FFFFFFF;
        final bb = BytesBuilder(copy: false)..add(connId);
        final hdr = ByteData(8)
          ..setUint32(0, 2) // scrape
          ..setUint32(4, reqTx);
        bb.add(hdr.buffer.asUint8List());
        for (final h in chunk) {
          final raw = _hexTo20(h);
          if (raw != null) {
            bb.add(raw);
            valid.add(h);
          }
        }
        if (valid.isEmpty) continue;
        sock.send(bb.takeBytes(), target, port);
        final resp = await waitPacket(const Duration(milliseconds: 1800));
        if (resp == null || resp.length < 8) continue;
        final rbd = ByteData.sublistView(resp);
        if (rbd.getUint32(0) != 2 || rbd.getUint32(4) != reqTx) continue;
        final count = math.min((resp.length - 8) ~/ 12, valid.length);
        for (var i = 0; i < count; i++) {
          final p = 8 + i * 12;
          final s = rbd.getUint32(p);
          final c = rbd.getUint32(p + 4);
          final l = rbd.getUint32(p + 8);
          result[valid[i]] = (s, c, l);
        }
      }
    } catch (_) {
    } finally {
      await sub?.cancel();
      sock?.close();
    }
    return result;
  }

  static String _urlEncodeBytes(Uint8List raw) {
    final sb = StringBuffer();
    for (final b in raw) {
      final isUnreserved = (b >= 0x41 && b <= 0x5A) ||
          (b >= 0x61 && b <= 0x7A) ||
          (b >= 0x30 && b <= 0x39) ||
          b == 0x2D || b == 0x5F || b == 0x2E || b == 0x7E;
      if (isUnreserved) {
        sb.writeCharCode(b);
      } else {
        sb.write('%${b.toRadixString(16).toUpperCase().padLeft(2, '0')}');
      }
    }
    return sb.toString();
  }

  static Map<String, (int, int, int)> _parseBencodeScrape(Uint8List data) {
    final out = <String, (int, int, int)>{};
    const needle = [0x35, 0x3a, 0x66, 0x69, 0x6c, 0x65, 0x73, 0x64]; // "5:filesd"
    var start = -1;
    for (var i = 0; i <= data.length - needle.length; i++) {
      var ok = true;
      for (var j = 0; j < needle.length; j++) {
        if (data[i + j] != needle[j]) {
          ok = false;
          break;
        }
      }
      if (ok) {
        start = i + needle.length;
        break;
      }
    }
    if (start < 0) return out;
    var i = start;

    Uint8List? readBytes() {
      var len = 0;
      var digits = 0;
      while (i < data.length && data[i] != 0x3a) {
        final c = data[i];
        if (c < 0x30 || c > 0x39) return null;
        len = len * 10 + (c - 0x30);
        digits++;
        i++;
      }
      if (digits == 0 || i >= data.length) return null;
      i++;
      if (i + len > data.length) return null;
      final slice = data.sublist(i, i + len);
      i += len;
      return slice;
    }

    int? readUint() {
      if (i >= data.length || data[i] != 0x69) return null;
      i++;
      var val = 0;
      var digits = 0;
      while (i < data.length && data[i] != 0x65) {
        final c = data[i];
        if (c < 0x30 || c > 0x39) return null;
        val = val * 10 + (c - 0x30);
        digits++;
        i++;
      }
      if (digits == 0 || i >= data.length) return null;
      i++;
      return val;
    }

    bool skipValue() {
      if (i >= data.length) return false;
      final b = data[i];
      if (b == 0x69) {
        i++;
        while (i < data.length && data[i] != 0x65) {
          i++;
        }
        if (i >= data.length) return false;
        i++;
        return true;
      } else if (b == 0x6c) {
        i++;
        while (i < data.length && data[i] != 0x65) {
          if (!skipValue()) return false;
        }
        if (i >= data.length) return false;
        i++;
        return true;
      } else if (b == 0x64) {
        i++;
        while (i < data.length && data[i] != 0x65) {
          if (readBytes() == null || !skipValue()) return false;
        }
        if (i >= data.length) return false;
        i++;
        return true;
      } else if (b >= 0x30 && b <= 0x39) {
        return readBytes() != null;
      }
      return false;
    }

    while (i < data.length && data[i] != 0x65) {
      final hashBytes = readBytes();
      if (hashBytes == null || hashBytes.length != 20 || i >= data.length || data[i] != 0x64) break;
      i++;
      var complete = 0, downloaded = 0, incomplete = 0;
      var okEntry = true;
      while (i < data.length && data[i] != 0x65) {
        final kb = readBytes();
        if (kb == null) return out;
        final key = ascii.decode(kb, allowInvalid: true);
        if (key == 'complete' || key == 'downloaded' || key == 'incomplete') {
          final v = readUint();
          if (v != null) {
            if (key == 'complete') complete = v;
            if (key == 'downloaded') downloaded = v;
            if (key == 'incomplete') incomplete = v;
          } else if (!skipValue()) {
            okEntry = false;
            break;
          }
        } else {
          if (!skipValue()) {
            okEntry = false;
            break;
          }
        }
      }
      if (!okEntry) break;
      if (i < data.length && data[i] == 0x65) i++;
      final hex = hashBytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
      out[hex] = (complete, downloaded, incomplete);
    }
    return out;
  }

  static Future<Map<String, (int, int, int)>> _scrapeAcademicHttp(List<String> hashes) async {
    final merged = <String, (int, int, int)>{};
    // Academic Torrents' PHP scrape endpoint only honors one `info_hash` per request,
    // so query top hits individually in small parallel batches.
    final top = hashes.length > 24 ? hashes.sublist(0, 24) : hashes;
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 5);
    try {
      for (var off = 0; off < top.length; off += 6) {
        final chunk = top.sublist(off, math.min(off + 6, top.length));
        await Future.wait(chunk.map((h) async {
          final raw = _hexTo20(h);
          if (raw == null) return;
          try {
            final req = await client.getUrl(
              Uri.parse('$_academicScrapeUrl?info_hash=${_urlEncodeBytes(raw)}'),
            );
            req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
            final res = await req.close().timeout(const Duration(seconds: 5));
            if (res.statusCode != 200) return;
            final bb = BytesBuilder(copy: false);
            await for (final c in res) {
              bb.add(c);
            }
            merged.addAll(_parseBencodeScrape(bb.takeBytes()));
          } catch (_) {}
        }));
      }
    } finally {
      client.close(force: true);
    }
    return merged;
  }

  static Future<Map<String, (int, int, int)>> _scrapeAll(List<String> hashes) async {
    if (hashes.isEmpty) return {};
    final subset = hashes.length > 222 ? hashes.sublist(0, 222) : hashes;
    final maps = await Future.wait([
      _scrapeAcademicHttp(subset),
      ..._scrapeHosts.map((t) => _scrapeTracker(t.$1, t.$2, subset)),
    ]);
    final merged = <String, (int, int, int)>{};
    for (final m in maps) {
      for (final e in m.entries) {
        final cur = merged[e.key];
        if (cur == null) {
          merged[e.key] = e.value;
        } else {
          merged[e.key] = (
            math.max(cur.$1, e.value.$1),
            math.max(cur.$2, e.value.$2),
            math.max(cur.$3, e.value.$3),
          );
        }
      }
    }
    return merged;
  }

  Future<(List<DiscoverItem>, int, int, String?)> searchArchivePage(
    String query,
    String category, {
    int start = 0,
    bool safeSearch = true,
  }) async {
    final q = query.trim().replaceAll(RegExp(r'[^A-Za-z0-9\s\-_.]'), ' ').trim();
    final tokens = q
        .split(RegExp(r'\s+'))
        .map(_escapeLuceneToken)
        .where((t) => t.isNotEmpty)
        .toList();
    if (tokens.isEmpty) return (<DiscoverItem>[], 0, 0, null);
    final tClause = tokens.map((t) => 'title:$t').join(' AND ');
    final sClause = tokens.map((t) => 'subject:$t').join(' AND ');
    final clause = switch (category) {
      'LLMs & AI' => 'AND (mediatype:data OR collection:opensource_software OR mediatype:software)',
      'Datasets' => 'AND (mediatype:data OR collection:opensource)',
      'Courses' => 'AND (mediatype:movies OR mediatype:audio OR collection:opensource)',
      'Books' => 'AND (mediatype:texts OR collection:gutenberg OR collection:opensource)',
      'Open Movies' => 'AND (collection:opensource_movies OR mediatype:movies)',
      'Audio' => 'AND (collection:opensource_audio OR mediatype:audio)',
      'Software' || 'Linux ISOs' => 'AND (collection:opensource_software OR mediatype:software)',
      _ => '',
    };
    final fullQ = clause.isEmpty
        ? '(($tClause) OR ($sClause)) AND -mediatype:(web collection) AND format:"Archive BitTorrent"'
        : '(($tClause) OR ($sClause)) $clause AND -mediatype:(web collection) AND format:"Archive BitTorrent"';
    final uri = Uri.https('archive.org', '/advancedsearch.php', {
      'q': fullQ,
      'fl[]': ['identifier', 'title', 'description', 'subject', 'collection', 'downloads', 'item_size', 'mediatype', 'creator', 'year'],
      'rows': '$_archivePageSize',
      'start': '$start',
      'sort[]': 'downloads desc',
      'output': 'json',
    });
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
    try {
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
      final res = await req.close().timeout(const Duration(seconds: 16));
      if (res.statusCode != 200) {
        return (<DiscoverItem>[], 0, 0, 'Search is temporarily unavailable');
      }
      final body = await res.transform(utf8.decoder).join();
      final decoded = jsonDecode(body) as Map<String, dynamic>;
      final resp = decoded['response'] as Map<String, dynamic>?;
      final total = (resp?['numFound'] as num?)?.toInt() ?? 0;
      final docs = (resp?['docs'] as List<dynamic>?) ?? const [];
      final qLc = q.toLowerCase();

      String firstStr(dynamic v) =>
          v is List ? (v.firstOrNull?.toString() ?? '') : (v?.toString() ?? '');
      String joinStr(dynamic v) =>
          v is List ? v.map((e) => e.toString()).join(' ') : (v?.toString() ?? '');

      final out = <DiscoverItem>[];
      var filteredAdult = 0;
      for (final d in docs) {
        if (d is! Map<String, dynamic>) continue;
        final id = (d['identifier'] as String?)?.trim() ?? '';
        if (id.isEmpty) continue;
        final title = firstStr(d['title']).isNotEmpty ? firstStr(d['title']) : id;
        final rawDescJoined = firstStr(d['description']);
        final subjects = joinStr(d['subject']);
        final collections = joinStr(d['collection']);
        if (safeSearch && _isExplicitContent(title, rawDescJoined, subjects, collections)) {
          filteredAdult++;
          continue;
        }
        final cleanDesc = _cleanDescriptionText(rawDescJoined);
        final fullDesc = cleanDesc.isNotEmpty
            ? cleanDesc
            : 'Archive.org public-license item with built-in HTTP web-seeds.';
        final sizeBytes = d['item_size'] is num ? (d['item_size'] as num).toInt() : 0;
        final dlCount = d['downloads'] is num ? (d['downloads'] as num).toInt() : 0;
        final media = switch (d['mediatype']?.toString() ?? '') {
          'texts' => 'Books',
          'movies' => 'Open Movies',
          'audio' => 'Audio',
          'software' => 'Software',
          'data' => 'Datasets',
          final other when other.isNotEmpty => other,
          _ => 'Archive',
        };
        final intent = classifyQueryIntent(q, category);
        final baseScore = computeHealthScore(
          queryLc: qLc,
          title: title,
          desc: fullDesc,
          seeders: 0,
          leechers: 0,
          downloads: dlCount,
          health: HealthStatus.webSeed,
        );
        final (warnings, mult) = inspectItemSafety(
          intent: intent,
          title: title,
          desc: fullDesc,
          category: media,
          sizeBytes: sizeBytes,
          health: HealthStatus.webSeed,
        );
        final score = (baseScore * mult).round().clamp(1, 100);
        out.add(DiscoverItem(
          id: id,
          title: title,
          subtitle: fullDesc.length > 100 ? '${fullDesc.substring(0, 100)}…' : fullDesc,
          fullDescription: fullDesc,
          category: media,
          torrentUrl: 'https://archive.org/download/$id/${id}_archive.torrent',
          thumbnailUrl: 'https://archive.org/services/img/$id',
          creator: _cleanText(firstStr(d['creator'])),
          year: firstStr(d['year']),
          health: HealthStatus.webSeed,
          sizeBytes: sizeBytes,
          sizeLabel: _fmtBytes(sizeBytes),
          downloads: dlCount,
          score: score,
          source: 'Archive',
          formatTags: extractFormatTags(title, fullDesc),
          warnings: warnings,
        ));
      }
      return (out, total, filteredAdult, null);
    } catch (e) {
      return (<DiscoverItem>[], 0, 0, 'Search is temporarily unavailable');
    } finally {
      client.close(force: true);
    }
  }

  Future<SearchBatch> search(String query, String provider,
      {bool safeSearch = true, String? language}) async {
    final q = query.trim();
    if (q.isEmpty) {
      return const SearchBatch(
        items: _curatedCatalog,
        academicMatches: 0,
        archiveTotal: 0,
        archiveLoaded: 0,
      );
    }
    final detectedIntent = classifyQueryIntent(q, 'All');
    final qLc = q.toLowerCase();
    final tokens = qLc.split(RegExp(r'\s+')).where((t) => t.isNotEmpty).toList();

    final results = await Future.wait([
      _loadAcademicIndex(),
      searchArchivePage(q, 'All', start: 0, safeSearch: safeSearch),
      _searchAggregator(q, detectedIntent, qLc, language, safeSearch, provider),
    ]);
    final acadAll = results[0] as List<_AcademicEntry>;
    final (archiveItems, archiveTotal, filteredAdult, archiveError) =
        results[1] as (List<DiscoverItem>, int, int, String?);
    final aggItems = results[2] as List<DiscoverItem>;

    final acadHits = acadAll.where((e) {
      if (safeSearch && _isExplicitContent(e.title, e.description, '', '')) return false;
      return tokens.every(
        (t) => e.titleLc.contains(t) || e.descLc.contains(t) || e.infoHash.contains(t),
      );
    }).toList();

    acadHits.sort((a, b) => relevanceScore(qLc, b.titleLc, b.descLc)
        .compareTo(relevanceScore(qLc, a.titleLc, a.descLc)));

    final scrape = await _scrapeAll(acadHits.map((e) => e.infoHash).toList());
    final seen = <String>{};
    final out = <DiscoverItem>[];

    for (final e in acadHits) {
      if (!seen.add(e.infoHash)) continue;
      final sData = scrape[e.infoHash];
      final seeders = sData?.$1 ?? 0;
      final completed = sData?.$2 ?? 0;
      final leechers = sData?.$3 ?? 0;
      final health = sData == null
          ? HealthStatus.unknown
          : (seeders >= 10
              ? HealthStatus.healthy
              : (seeders >= 1 ? HealthStatus.lowPeers : HealthStatus.dead));
      final baseScore = computeHealthScore(
        queryLc: qLc,
        title: e.title,
        desc: e.description,
        seeders: seeders,
        leechers: leechers,
        downloads: completed,
        health: health,
      );
      final (warnings, mult) = inspectItemSafety(
        intent: detectedIntent,
        title: e.title,
        desc: e.description,
        category: e.displayCategory,
        sizeBytes: e.sizeBytes,
        health: health,
      );
      final score = (baseScore * mult).round().clamp(1, 100);
      out.add(DiscoverItem(
        id: 'at_${e.infoHash}',
        title: e.title,
        subtitle: e.description.length > 100
            ? '${e.description.substring(0, 100)}…'
            : (e.description.isNotEmpty ? e.description : 'Academic Torrents · ${e.category}'),
        fullDescription: e.description,
        category: e.displayCategory,
        torrentUrl: 'https://academictorrents.com/download/${e.infoHash}.torrent',
        infoHash: e.infoHash,
        creator: 'Academic Torrents',
        seeders: seeders,
        leechers: leechers,
        health: health,
        sizeBytes: e.sizeBytes,
        sizeLabel: _fmtBytes(e.sizeBytes),
        downloads: completed,
        score: score,
        source: 'Academic',
        formatTags: extractFormatTags(e.title, e.description),
        warnings: warnings,
      ));
    }

    for (final it in archiveItems) {
      if (seen.add(it.id)) out.add(it);
    }

    // Merge multi-source aggregator results (Knaben, 1337x, TamilMV, YTS,
    // Nyaa, FitGirl, DODI, TPB, Academic, Archive), deduped by id.
    for (final it in aggItems) {
      if (seen.add(it.id)) out.add(it);
    }

    // Provider filter: keep only items from the selected provider.
    // "RawTorrent" keeps everything — unified results across the aggregator.
    if (provider != 'RawTorrent') {
      out.removeWhere((i) => !_providerMatches(i.source, provider));
    }

    return SearchBatch(
      items: sortDiscoverItems(out, SortMode.bestMatch),
      academicMatches: acadHits.length,
      archiveTotal: archiveTotal,
      archiveLoaded: archiveItems.length + filteredAdult,
      detectedIntent: detectedIntent,
      filteredAdult: filteredAdult,
      archiveError: archiveError,
    );
  }

  // ===== Multi-source torrent aggregator (Knaben, YTS, Nyaa) =====
  //
  // Free-tier friendly: calls public APIs/RSS directly from the client (no hosted backend).
  // Mirrors the Rust `rawtorrent-aggregator` crate's unified model + filtering pipeline so
  // desktop (GPUI) and mobile (Flutter) return consistent results. Sources that report no peer
  // counts keep their results; the local pipeline drops low-seeder / empty-magnet items.

  static const _knabenApiUrl = 'https://api.knaben.org/v2/search';
  static const _ytsApiUrl = 'https://yts.mx/api/v2/list_movies.json';
  static const _nyaaRssUrl = 'https://nyaa.si/';

  /// Fan out to all aggregator sources, then apply the local pipeline (min-seeders filter,
  /// info-hash dedup keeping the highest seeders, seeder-descending sort).
  /// Hosted aggregator worker (Cloudflare Workers): one shared cache across all devices and
  /// all 8 sources. Override at build time with
  /// `--dart-define=RAWTORRENT_AGGREGATOR_URL=https://your-worker.example.com`.
  static const _workerUrl = String.fromEnvironment(
    'RAWTORRENT_AGGREGATOR_URL',
    defaultValue: 'https://rawtorrent-aggregator.rawtorrent-aggregator.workers.dev',
  );

  static Future<List<DiscoverItem>> _searchAggregator(
    String query,
    QueryIntent intent,
    String qLc,
    String? language,
    bool safeSearch,
    String provider,
  ) async {
    // 1. Prefer the hosted worker (shared cache, all 10 sources).
    final worker =
        await _workerSearch(query, language, safeSearch, intent, qLc, provider);
    if (worker != null) return worker;
    // 2. Fallback: direct in-Dart fan-out (search keeps working if the worker is down).
    final settled = await Future.wait([
      _knabenSearch(query, intent, qLc).catchError((_) => <DiscoverItem>[]),
      _ytsSearch(query, intent, qLc).catchError((_) => <DiscoverItem>[]),
      _nyaaSearch(query, intent, qLc).catchError((_) => <DiscoverItem>[]),
    ]);
    final all = <DiscoverItem>[
      for (final list in settled) ...list,
    ];
    return _filterAggregator(all, language, safeSearch, provider);
  }

  /// Call the hosted worker's `/api/v1/all/search`. Returns null on any failure so the
  /// caller falls back to the direct fan-out path — the swap is invisible to the user.
  static Future<List<DiscoverItem>?> _workerSearch(
    String query,
    String? language,
    bool safeSearch,
    QueryIntent intent,
    String qLc,
    String provider,
  ) async {
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 8);
    try {
      final langParam =
          language != null ? '&language=${Uri.encodeComponent(language)}' : '';
      final srcParam = _providerSource(provider) != null
          ? '&source=${Uri.encodeComponent(_providerSource(provider)!)}'
          : '';
      final uri = Uri.parse(
        '$_workerUrl/api/v1/all/search?query=${Uri.encodeComponent(query)}'
        '&limit=60&min_seeders=10$langParam$srcParam',
      );
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
      final res = await req.close().timeout(const Duration(seconds: 12));
      if (res.statusCode != 200) return null;
      final body = await res.transform(utf8.decoder).join();
      final json = jsonDecode(body);
      final data = (json['data'] as List?) ?? [];
      final out = <DiscoverItem>[];
      for (final t in data) {
        final item = _mapWorkerItem(t, intent, qLc);
        if (item == null) continue;
        if (safeSearch &&
            _isExplicitContent(item.title, item.fullDescription, '', '')) {
          continue;
        }
        // Providers whose source ids the worker does not filter on itself
        // (Academic, Archive) are matched client-side.
        if (provider != 'RawTorrent' && !_providerMatches(item.source, provider)) {
          continue;
        }
        out.add(item);
      }
      return out;
    } catch (_) {
      return null; // worker unreachable → caller falls back to direct fan-out
    } finally {
      client.close(force: true);
    }
  }

  /// Provider chip → aggregator source id sent to the worker (`null` = all providers).
  static String? _providerSource(String provider) {
    switch (provider) {
      case 'Knaben':
        return 'knaben';
      case '1337x':
        return '1337x';
      case 'PirateBay':
        return 'tpb';
      case 'TamilMV':
        return 'tamilmv';
      case 'YTS':
        return 'yts';
      case 'Nyaa':
        return 'nyaa';
      case 'FitGirl':
        return 'fitgirl';
      case 'DODI':
        return 'dodi';
      default:
        return null; // RawTorrent / Academic / Archive
    }
  }

  /// Whether an item's source label matches the selected provider chip.
  /// Mirrors `rawtorrent_aggregator`'s GPUI `provider_matches` (case-insensitive).
  static bool _providerMatches(String itemSource, String provider) {
    final s = itemSource.toLowerCase();
    switch (provider) {
      case 'RawTorrent':
      case 'All':
        return true;
      case 'Knaben':
        return s == 'knaben';
      case '1337x':
        return s == '1337x';
      case 'PirateBay':
        return s == 'tpb' || s == 'piratebay';
      case 'TamilMV':
        return s == 'tamilmv';
      case 'YTS':
        return s == 'yts';
      case 'Nyaa':
        return s == 'nyaa';
      case 'FitGirl':
        return s == 'fitgirl';
      case 'DODI':
        return s == 'dodi';
      case 'Academic':
        return s == 'academic';
      case 'Archive':
        return s == 'archive';
      default:
        return true;
    }
  }

  /// Map a worker `UnifiedTorrent` JSON item into a `DiscoverItem`, reusing the same
  /// scoring/health helpers as the direct-source paths. The worker already applied the
  /// seeders filter, language filter, info-hash dedup, and seeders-desc sort.
  static DiscoverItem? _mapWorkerItem(dynamic t, QueryIntent intent, String qLc) {
    if (t is! Map) return null;
    final title = (t['title'] as String?)?.trim();
    if (title == null || title.isEmpty) return null;
    final magnet = t['magnet_uri'] as String?;
    final download = t['download_url'] as String?;
    final torrentUrl = (magnet != null && magnet.trim().isNotEmpty) ? magnet : download;
    if (torrentUrl == null || torrentUrl.trim().isEmpty) return null;

    final rawSource = (t['source'] as String?) ?? 'worker';
    final source = rawSource.isEmpty
        ? 'Worker'
        : rawSource[0].toUpperCase() + rawSource.substring(1);
    final hash = t['info_hash'] as String?;
    final desc = (t['description'] as String?) ?? '';
    final rawCategory = (t['category'] as String?)?.trim();
    final seedersNum = t['seeders'] as num?;
    final seeders = seedersNum?.toInt() ?? 0;
    // WP-sourced items have no peer data (null) → Unverified, not Dead.
    final health = seedersNum == null
        ? HealthStatus.unknown
        : (seeders >= 10
            ? HealthStatus.healthy
            : (seeders >= 1 ? HealthStatus.lowPeers : HealthStatus.dead));
    final extra = t['extra'] as Map?;

    return _buildAggregatorItem(
      id: 'agg_w_${rawSource}_${hash ?? title.toLowerCase()}',
      title: title,
      desc: desc,
      category: (rawCategory != null && rawCategory.isNotEmpty) ? rawCategory : 'General',
      source: source,
      seeders: seeders,
      leechers: (t['leechers'] as num?)?.toInt() ?? 0,
      sizeBytes: (t['size_bytes'] as num?)?.toInt() ?? 0,
      downloads: (extra?['grabs'] as num?)?.toInt() ?? 0,
      health: health,
      qLc: qLc,
      intent: intent,
      infoHash: hash,
      magnet: magnet,
      posterUrl: t['poster_image_url'] as String?,
      creator: (extra?['tracker'] as String?) ?? source,
      year: _aggExtractYear(t['publish_date'] as String?),
      torrentUrl: torrentUrl,
    );
  }

  /// Local pipeline mirroring `rawtorrent_aggregator::pipeline::apply`: drop low-seeder and
  /// empty-magnet results, apply the optional provider, language and safe-search filters,
  /// dedup by info_hash (keep highest seeders), sort by seeders desc.
  static List<DiscoverItem> _filterAggregator(
      List<DiscoverItem> items, String? language, bool safeSearch, String provider) {
    const minSeeders = 10;
    final best = <String, DiscoverItem>{};
    for (final it in items) {
      if (it.torrentUrl == null || it.torrentUrl!.trim().isEmpty) continue;
      if (it.seeders < minSeeders) continue;
      if (provider != 'RawTorrent' && !_providerMatches(it.source, provider)) continue;
      if (language != null && !_languageOk(it, language)) continue;
      if (safeSearch &&
          _isExplicitContent(it.title, it.fullDescription, '', '')) {
        continue;
      }
      final key = (it.infoHash != null && it.infoHash!.isNotEmpty)
          ? it.infoHash!.toLowerCase()
          : 'title:${it.title.toLowerCase()}|${it.source}';
      final cur = best[key];
      if (cur == null || it.seeders >= cur.seeders) best[key] = it;
    }
    return best.values.toList()..sort((a, b) => b.seeders.compareTo(a.seeders));
  }

  /// Client-side language check. For Hindi, sources often ignore the language param, so we fall
  /// back to a title-keyword match (mirrors `rawtorrent_aggregator::pipeline::looks_hindi`).
  static bool _languageOk(DiscoverItem it, String want) {
    final w = want.toLowerCase();
    final hay = '${it.title} ${it.category}'.toLowerCase();
    if (w == 'hindi') return looksHindi(it.title) || hay.contains('hindi');
    if (w == 'multi') return looksHindi(it.title) || hay.contains('multi');
    return true; // unknown language preference → don't exclude
  }

  /// True if a title carries a common Hindi release tag.
  static bool looksHindi(String title) {
    final t = title.toLowerCase();
    return t.contains('hindi') || t.contains('bollywood');
  }

  static Future<List<DiscoverItem>> _knabenSearch(
      String query, QueryIntent intent, String qLc) async {
    final uri = Uri.parse('$_knabenApiUrl?q=${Uri.encodeComponent(query)}');
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
    try {
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
      final res = await req.close().timeout(const Duration(seconds: 18));
      if (res.statusCode != 200) return [];
      final body = await res.transform(utf8.decoder).join();
      final json = jsonDecode(body);
      final hits = (json['hits'] as List?) ?? [];
      final out = <DiscoverItem>[];
      for (final h in hits) {
        final item = _mapKnabenHit(h, intent, qLc);
        if (item != null) out.add(item);
      }
      return out;
    } finally {
      client.close(force: true);
    }
  }

  static DiscoverItem? _mapKnabenHit(dynamic h, QueryIntent intent, String qLc) {
    final title = (h['title'] as String?)?.trim();
    if (title == null || title.isEmpty) return null;
    final hash = (h['hash'] as String?)?.toLowerCase();
    final magnetUrl = h['magnetUrl'] as String?;
    final magnet = (magnetUrl != null && magnetUrl.trim().isNotEmpty)
        ? magnetUrl
        : (hash != null ? _aggMagnetFromHash(hash, title) : null);
    if (magnet == null || magnet.trim().isEmpty) return null;
    final bytes = (h['bytes'] as num?)?.toInt() ?? 0;
    final seeders =
        (h['liveSeeders'] as num?)?.toInt() ?? (h['seeders'] as num?)?.toInt() ?? 0;
    final leechers =
        (h['livePeers'] as num?)?.toInt() ?? (h['peers'] as num?)?.toInt() ?? 0;
    final category = (h['category'] as String?)?.trim();
    final tracker = h['tracker'] as String?;
    final desc = _cleanText(h['description'] as String? ?? '');
    final date = (h['date'] as String?) ?? (h['lastSeen'] as String?);
    final grabs = (h['grabs'] as num?)?.toInt() ?? 0;
    final health = seeders >= 10
        ? HealthStatus.healthy
        : (seeders >= 1 ? HealthStatus.lowPeers : HealthStatus.dead);
    return _buildAggregatorItem(
      id: 'agg_knaben_${hash ?? title.toLowerCase()}',
      title: title,
      desc: desc,
      category: (category != null && category.isNotEmpty) ? category : 'General',
      source: 'Knaben',
      seeders: seeders,
      leechers: leechers,
      sizeBytes: bytes,
      downloads: grabs,
      health: health,
      qLc: qLc,
      intent: intent,
      infoHash: hash,
      magnet: magnet,
      creator: tracker ?? 'Knaben',
      year: _aggExtractYear(date),
    );
  }

  static Future<List<DiscoverItem>> _ytsSearch(
      String query, QueryIntent intent, String qLc) async {
    final uri =
        Uri.parse('$_ytsApiUrl?query_term=${Uri.encodeComponent(query)}&limit=20');
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
    try {
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
      final res = await req.close().timeout(const Duration(seconds: 18));
      if (res.statusCode != 200) return [];
      final body = await res.transform(utf8.decoder).join();
      final json = jsonDecode(body);
      final movies = (json['data']?['movies'] as List?) ?? [];
      final out = <DiscoverItem>[];
      for (final m in movies) {
        final item = _mapYtsMovie(m, intent, qLc);
        if (item != null) out.add(item);
      }
      return out;
    } finally {
      client.close(force: true);
    }
  }

  static DiscoverItem? _mapYtsMovie(dynamic m, QueryIntent intent, String qLc) {
    final title = (m['title_long'] as String?) ?? (m['title'] as String?) ?? '';
    if (title.trim().isEmpty) return null;
    final torrents = (m['torrents'] as List?) ?? [];
    if (torrents.isEmpty) return null;
    // Pick the highest-seeder torrent for this movie.
    dynamic best = torrents.first;
    for (final t in torrents) {
      if (((t['seed'] as num?)?.toInt() ?? 0) >
          ((best['seed'] as num?)?.toInt() ?? 0)) {
        best = t;
      }
    }
    final hash = (best['hash'] as String?)?.toLowerCase();
    final magnetUrl = best['url'] as String?;
    final magnet = (magnetUrl != null && magnetUrl.startsWith('magnet:'))
        ? magnetUrl
        : (hash != null ? _aggMagnetFromHash(hash, title) : null);
    if (magnet == null) return null;
    final sizeBytes = _aggParseSize((best['size'] as String?) ?? '') ?? 0;
    final seeders = (best['seed'] as num?)?.toInt() ?? 0;
    final leechers = (best['peers'] as num?)?.toInt() ?? 0;
    final genres = (m['genres'] as List?) ?? [];
    final category = genres.isNotEmpty ? genres.first.toString() : 'Movies';
    final poster = (m['large_cover_image'] as String?) ?? (m['poster_image'] as String?);
    final yearVal = (m['year'] as num?)?.toInt();
    final summary = _cleanText(m['summary'] as String? ?? '');
    final health = seeders >= 10
        ? HealthStatus.healthy
        : (seeders >= 1 ? HealthStatus.lowPeers : HealthStatus.dead);
    return _buildAggregatorItem(
      id: 'agg_yts_${hash ?? title.toLowerCase()}',
      title: title,
      desc: summary,
      category: category,
      source: 'YTS',
      seeders: seeders,
      leechers: leechers,
      sizeBytes: sizeBytes,
      downloads: 0,
      health: health,
      qLc: qLc,
      intent: intent,
      infoHash: hash,
      magnet: magnet,
      posterUrl: poster,
      creator: 'YTS',
      year: yearVal != null ? yearVal.toString() : '',
    );
  }

  static Future<List<DiscoverItem>> _nyaaSearch(
      String query, QueryIntent intent, String qLc) async {
    final uri = Uri.parse('$_nyaaRssUrl?page=rss&q=${Uri.encodeComponent(query)}');
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
    try {
      final req = await client.getUrl(uri);
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
      final res = await req.close().timeout(const Duration(seconds: 18));
      if (res.statusCode != 200) return [];
      final body = await res.transform(utf8.decoder).join();
      final out = <DiscoverItem>[];
      var rest = body;
      while (true) {
        final start = rest.indexOf('<item>');
        if (start < 0) break;
        final afterStart = start + 6;
        final endTag = rest.indexOf('</item>', afterStart);
        final block = endTag < 0
            ? rest.substring(afterStart)
            : rest.substring(afterStart, endTag);
        final item = _mapNyaaItem(block, intent, qLc);
        if (item != null) out.add(item);
        if (endTag < 0) break;
        rest = rest.substring(endTag + 7);
      }
      return out;
    } finally {
      client.close(force: true);
    }
  }

  static DiscoverItem? _mapNyaaItem(String block, QueryIntent intent, String qLc) {
    final title = _tag(block, 'title');
    if (title == null || title.trim().isEmpty) return null;
    final hash = _tag(block, 'nyaa:infoHash')?.toLowerCase();
    final seeders = int.tryParse(_tag(block, 'nyaa:seeders')?.trim() ?? '') ?? 0;
    final leechers = int.tryParse(_tag(block, 'nyaa:leechers')?.trim() ?? '') ?? 0;
    final sizeBytes = _aggParseSize(_tag(block, 'nyaa:size') ?? '') ?? 0;
    final category = _tag(block, 'nyaa:category');
    final pubDate = _tag(block, 'pubDate');
    final magnet = _aggMagnetFromHash(hash ?? '0000000000000000000000000000000000000000', title);
    final health = seeders >= 10
        ? HealthStatus.healthy
        : (seeders >= 1 ? HealthStatus.lowPeers : HealthStatus.dead);
    return _buildAggregatorItem(
      id: 'agg_nyaa_${hash ?? title.toLowerCase()}',
      title: title,
      desc: '',
      category: category ?? 'General',
      source: 'Nyaa',
      seeders: seeders,
      leechers: leechers,
      sizeBytes: sizeBytes,
      downloads: 0,
      health: health,
      qLc: qLc,
      intent: intent,
      infoHash: hash,
      magnet: magnet,
      creator: 'Nyaa',
      year: _aggExtractYear(pubDate),
    );
  }

  /// Shared mapper: builds a `DiscoverItem` from aggregator fields, computing score/health/
  /// warnings via the same helpers the academic/archive paths use for consistent ranking.
  static DiscoverItem _buildAggregatorItem({
    required String id,
    required String title,
    required String desc,
    required String category,
    required String source,
    required int seeders,
    required int leechers,
    required int sizeBytes,
    required int downloads,
    required HealthStatus health,
    required String qLc,
    required QueryIntent intent,
    String? infoHash,
    String? magnet,
    String? posterUrl,
    String creator = '',
    String year = '',
    String? torrentUrl,
  }) {
    final baseScore = computeHealthScore(
      queryLc: qLc,
      title: title,
      desc: desc,
      seeders: seeders,
      leechers: leechers,
      downloads: downloads,
      health: health,
    );
    final (warnings, mult) = inspectItemSafety(
      intent: intent,
      title: title,
      desc: desc,
      category: category,
      sizeBytes: sizeBytes,
      health: health,
    );
    final score = (baseScore * mult).round().clamp(1, 100);
    final subtitle = desc.length > 100
        ? '${desc.substring(0, 100)}…'
        : (desc.isNotEmpty ? desc : '$source · $category');
    return DiscoverItem(
      id: id,
      title: title,
      subtitle: subtitle,
      fullDescription: desc,
      category: category,
      torrentUrl: torrentUrl ?? magnet,
      infoHash: infoHash,
      thumbnailUrl: posterUrl,
      creator: creator.isNotEmpty ? creator : source,
      year: year,
      seeders: seeders,
      leechers: leechers,
      health: health,
      sizeBytes: sizeBytes,
      sizeLabel: _fmtBytes(sizeBytes),
      downloads: downloads,
      score: score,
      source: source,
      formatTags: extractFormatTags(title, desc),
      warnings: warnings,
    );
  }

  static String _aggMagnetFromHash(String hash, String name) =>
      'magnet:?xt=urn:btih:${hash.toLowerCase()}&dn=${Uri.encodeComponent(name)}'
      '&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce'
      '&tr=udp%3A%2F%2Fopen.stealth.si%3A80%2Fannounce';

  static String _aggExtractYear(String? date) {
    if (date == null || date.isEmpty) return '';
    return RegExp(r'\d{4}').firstMatch(date)?.group(0) ?? '';
  }

  /// Parse human sizes like "624.0 MiB", "1.5 GB", "700 MiB" into bytes.
  static int? _aggParseSize(String s) {
    s = s.trim();
    final m = RegExp(r'^([\d.,]+)\s*([a-zA-Z]*)').firstMatch(s);
    if (m == null) return null;
    final num = double.tryParse(m.group(1)!.replaceAll(',', ''));
    if (num == null) return null;
    final double mult = switch (m.group(2)!.toLowerCase()) {
      'b' || '' => 1,
      'kib' || 'kb' || 'k' => 1024,
      'mib' || 'mb' || 'm' => 1024 * 1024,
      'gib' || 'gb' || 'g' => 1024 * 1024 * 1024,
      'tib' || 'tb' || 't' => 1024 * 1024 * 1024 * 1024,
      _ => 0,
    };
    return mult == 0 ? null : (num * mult).round();
  }
}

class DiscoverPage extends StatefulWidget {
  final bool isDark;
  final VoidCallback onToggleTheme;
  final ValueChanged<String> onAdded;
  final ValueChanged<String> onError;

  const DiscoverPage({
    super.key,
    required this.isDark,
    required this.onToggleTheme,
    required this.onAdded,
    required this.onError,
  });

  @override
  State<DiscoverPage> createState() => _DiscoverPageState();
}

class _DiscoverPageState extends State<DiscoverPage> {
  final TextEditingController _queryCtrl = TextEditingController();
  final FocusNode _queryFocus = FocusNode();
  final TorrentSearchService _service = TorrentSearchService();

  bool _searching = false;
  bool _loadingMore = false;
  bool _hideDead = true;
  bool _safeSearch = true;
  bool _hindiFilter = false;
  int _searchSeq = 0;
  SortMode _sortMode = SortMode.bestMatch;
  String? _searchError;
  String? _expandedId;
  String _activeProvider = 'RawTorrent';
  List<DiscoverItem> _results = const [];
  int _academicMatches = 0;
  int _archiveTotal = 0;
  int _archiveLoaded = 0;
  int _filteredAdult = 0;
  QueryIntent _detectedIntent = QueryIntent.general;
  DiscoverItem? _confirmItem;
  final Set<String> _downloadingIds = {};

  /// Provider chips shown in Discover — "RawTorrent" is our custom aggregator
  /// (all sources); the rest are direct providers so the user knows exactly
  /// where the file will come from.
  static const _providers = [
    'RawTorrent',
    'Knaben',
    '1337x',
    'PirateBay',
    'TamilMV',
    'YTS',
    'Nyaa',
    'FitGirl',
    'DODI',
    'Academic',
    'Archive',
  ];

  @override
  void initState() {
    super.initState();
    _queryFocus.addListener(() {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _queryCtrl.dispose();
    _queryFocus.dispose();
    super.dispose();
  }

  Future<void> _search(String rawQuery) async {
    final q = rawQuery.trim();
    final seq = ++_searchSeq;
    if (q.isEmpty) {
      setState(() {
        _results = const [];
        _academicMatches = 0;
        _archiveTotal = 0;
        _archiveLoaded = 0;
        _filteredAdult = 0;
        _expandedId = null;
        _searchError = null;
        _searching = false;
        _loadingMore = false;
      });
      return;
    }
    setState(() {
      _searching = true;
      _loadingMore = false;
      _expandedId = null;
      _searchError = null;
    });

    try {
      final batch = await _service.search(
        q,
        _activeProvider,
        safeSearch: _safeSearch,
        language: _hindiFilter ? 'hindi' : null,
      );
      if (!mounted || seq != _searchSeq) return;
      setState(() {
        _results = batch.items;
        _academicMatches = batch.academicMatches;
        _archiveTotal = batch.archiveTotal;
        _archiveLoaded = batch.archiveLoaded;
        _filteredAdult = batch.filteredAdult;
        _detectedIntent = batch.detectedIntent;
        _searching = false;
        if (batch.items.isEmpty) {
          _searchError = batch.archiveError != null
              ? 'No results found right now. Please try again.'
              : 'No open-data or public-domain torrents found for "$q".';
        } else if (batch.archiveError != null) {
          _searchError = 'Some sources are temporarily unavailable — showing available results.';
        }
      });
    } catch (e) {
      if (!mounted || seq != _searchSeq) return;
      setState(() {
        _searching = false;
        _searchError = 'Search failed: $e';
      });
    }
  }

  Future<void> _loadMore() async {
    if (_loadingMore || _archiveLoaded >= _archiveTotal) return;
    final q = _queryCtrl.text.trim();
    if (q.isEmpty) return;
    final seq = _searchSeq;
    setState(() => _loadingMore = true);
    try {
      final (more, total, filtered, err) = await _service.searchArchivePage(
        q,
        'All',
        start: _archiveLoaded,
        safeSearch: _safeSearch,
      );
      if (!mounted || seq != _searchSeq) return;
      final existing = _results.map((e) => e.id).toSet();
      final next = List<DiscoverItem>.from(_results);
      for (final m in more) {
        if (existing.add(m.id)) next.add(m);
      }
      final consumed = more.length + filtered;
      setState(() {
        _results = next;
        if (consumed == 0) {
          _archiveTotal = _archiveLoaded;
        } else {
          _archiveLoaded += consumed;
          _archiveTotal = math.max(total, _archiveLoaded);
          _filteredAdult += filtered;
        }
        if (err != null) _searchError = err;
        _loadingMore = false;
      });
    } catch (_) {
      if (mounted && seq == _searchSeq) setState(() => _loadingMore = false);
    }
  }

  Future<void> _downloadDirect(DiscoverItem item) async {
    if (_downloadingIds.contains(item.id)) return;
    HapticFeedback.lightImpact();
    setState(() => _downloadingIds.add(item.id));
    try {
      final url = item.torrentUrl;
      if (url == null || url.isEmpty) {
        widget.onError('No .torrent link available for this item.');
        return;
      }
      // Aggregator results are magnet-centric: hand magnets straight to the engine.
      if (url.startsWith('magnet:')) {
        final (id, err) = await EngineBridge.addMagnet(url);
        if (id >= 0) {
          widget.onAdded(item.title);
        } else {
          widget.onError(err.isNotEmpty ? err : 'Could not start download');
        }
        return;
      }
      final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
      try {
        final req = await client.getUrl(Uri.parse(url));
        req.followRedirects = true;
        req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent/0.2');
        final res = await req.close().timeout(const Duration(seconds: 18));
        if (res.statusCode != 200) {
          widget.onError('Could not open this torrent file. Please try again.');
          return;
        }
        final builder = BytesBuilder(copy: false);
        var total = 0;
        await for (final chunk in res) {
          total += chunk.length;
          if (total > 16 * 1024 * 1024) {
            widget.onError('.torrent file exceeded 16 MB limit.');
            return;
          }
          builder.add(chunk);
        }
        final bytes = builder.takeBytes();
        if (bytes.isEmpty) {
          widget.onError('Downloaded .torrent file was empty.');
          return;
        }
        final (id, err) = await EngineBridge.addTorrentBytes(bytes);
        if (id >= 0) {
          widget.onAdded(item.title);
        } else {
          widget.onError(err.isNotEmpty ? err : 'Could not start download');
        }
      } finally {
        client.close(force: true);
      }
    } catch (e) {
      widget.onError('Direct download failed: $e');
    } finally {
      if (mounted) setState(() => _downloadingIds.remove(item.id));
    }
  }

  Widget _buildPoster(DiscoverItem item) {
    final fallback = Container(
      width: 50,
      height: 60,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(10),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: artworkGradientFor(item.title),
        ),
      ),
      alignment: Alignment.center,
      child: Text(
        switch (item.category) {
          'LLMs & AI' => 'AI',
          'Datasets' => 'DB',
          'Books' => 'BK',
          'Open Movies' => 'MV',
          'Audio' => 'AU',
          'Linux ISOs' => 'OS',
          _ => '↓',
        },
        style: musicStyle(color: const Color(0xFFFFFFFF), size: 13, weight: FontWeight.w800),
      ),
    );
    final url = item.thumbnailUrl;
    if (url == null || url.isEmpty) return fallback;
    return ClipRRect(
      borderRadius: BorderRadius.circular(10),
      child: Image.network(
        url,
        width: 50,
        height: 60,
        cacheWidth: 120,
        cacheHeight: 144,
        fit: BoxFit.cover,
        errorBuilder: (_, _, _) => fallback,
        loadingBuilder: (_, child, progress) => progress == null ? child : fallback,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = MusicTheme.of(context);
    final showingCurated = _queryCtrl.text.trim().isEmpty && _results.isEmpty;
    final rawList = showingCurated
        ? _curatedCatalog
            .where((i) => TorrentSearchService._providerMatches(i.source, _activeProvider))
            .toList()
        : _results;
    final deadCount = rawList.where((i) => i.health == HealthStatus.dead).length;
    final filtered = _hideDead
        ? rawList.where((i) => i.health != HealthStatus.dead).toList()
        : rawList;
    final items = sortDiscoverItems(filtered, _sortMode);
    final canLoadMore = !showingCurated && _archiveLoaded < _archiveTotal && _archiveTotal > 0;

    return Stack(
      children: [
        SafeArea(
          bottom: false,
          child: ListView(
            padding: const EdgeInsets.only(bottom: 160),
            children: [
          AppleLargeHeader(
            title: 'Discover',
            isDark: widget.isDark,
            onToggleTheme: widget.onToggleTheme,
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 12),
            child: Text(
              'Search datasets, AI models, books, movies, audio, and software with live availability checks.',
              style: musicStyle(color: p.textSecondary, size: 12.5, height: 1.32),
            ),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () {
                _queryFocus.requestFocus();
                SystemChannels.textInput.invokeMethod('TextInput.show');
              },
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                decoration: BoxDecoration(
                  color: p.isDark ? p.card : p.groupedBg,
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(
                    color: _queryFocus.hasFocus ? p.accent : p.hairline,
                    width: _queryFocus.hasFocus ? 1.5 : 1.0,
                  ),
                ),
                child: Row(
                  children: [
                    AMGlyph(AMIcon.search, size: 18, color: p.textSecondary),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Stack(
                        alignment: Alignment.centerLeft,
                        children: [
                          if (_queryCtrl.text.isEmpty)
                            IgnorePointer(
                              child: Text(
                                'Search LLMs, datasets, books, movies…',
                                style: musicStyle(color: p.textTertiary, size: 14.5, weight: FontWeight.w500),
                              ),
                            ),
                          EditableText(
                            controller: _queryCtrl,
                            focusNode: _queryFocus,
                            style: musicStyle(color: p.text, size: 14.5, weight: FontWeight.w500),
                            cursorColor: p.accent,
                            backgroundCursorColor: p.fill,
                            showCursor: true,
                            enableInteractiveSelection: true,
                            autocorrect: false,
                            textInputAction: TextInputAction.search,
                            onChanged: (_) => setState(() {}),
                            onSubmitted: _search,
                          ),
                        ],
                      ),
                    ),
                    if (_queryCtrl.text.isNotEmpty)
                      GestureDetector(
                        onTap: () {
                          _queryCtrl.clear();
                          setState(() {
                            _results = const [];
                            _academicMatches = 0;
                            _archiveTotal = 0;
                            _archiveLoaded = 0;
                            _expandedId = null;
                            _searchError = null;
                          });
                          _queryFocus.requestFocus();
                        },
                        child: Padding(
                          padding: const EdgeInsets.only(right: 8),
                          child: AMGlyph(AMIcon.close, size: 16, color: p.textSecondary),
                        ),
                      ),
                    GestureDetector(
                      onTap: () {
                        _queryFocus.unfocus();
                        _search(_queryCtrl.text);
                      },
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                        decoration: BoxDecoration(color: p.accent, borderRadius: BorderRadius.circular(999)),
                        child: Text(
                          _searching ? '…' : 'Search',
                          style: musicStyle(color: const Color(0xFFFFFFFF), size: 12.5, weight: FontWeight.w700),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 12),
          SizedBox(
            height: 34,
            child: ListView.separated(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 20),
              itemCount: _providers.length,
              separatorBuilder: (_, _) => const SizedBox(width: 8),
              itemBuilder: (_, i) {
                final c = _providers[i];
                final sel = c == _activeProvider;
                return GestureDetector(
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() => _activeProvider = c);
                    if (_queryCtrl.text.trim().isNotEmpty) _search(_queryCtrl.text);
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: sel ? p.accent : (p.isDark ? p.card : p.groupedBg),
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Text(
                      c,
                      style: musicStyle(
                        color: sel ? const Color(0xFFFFFFFF) : p.text,
                        size: 12.5,
                        weight: FontWeight.w700,
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
          const SizedBox(height: 8),
          // Sort pills + Hide Dead toggle
          SizedBox(
            height: 32,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 20),
              children: [
                for (final mode in SortMode.values)
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: GestureDetector(
                      onTap: () {
                        HapticFeedback.selectionClick();
                        setState(() => _sortMode = mode);
                      },
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: _sortMode == mode ? p.accentSoft : p.fill,
                          borderRadius: BorderRadius.circular(8),
                          border: Border.all(
                            color: _sortMode == mode ? p.accent : p.hairline,
                          ),
                        ),
                        child: Text(
                          mode.label,
                          style: musicStyle(
                            color: _sortMode == mode ? p.accent : p.textSecondary,
                            size: 11.5,
                            weight: FontWeight.w700,
                          ),
                        ),
                      ),
                    ),
                  ),
                GestureDetector(
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() => _hideDead = !_hideDead);
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: _hideDead ? const Color(0x28FF453A) : p.fill,
                      borderRadius: BorderRadius.circular(8),
                      border: Border.all(
                        color: _hideDead ? const Color(0xFFFF453A) : p.hairline,
                      ),
                    ),
                    child: Text(
                      'Hide Dead ($deadCount)',
                      style: musicStyle(
                        color: _hideDead ? const Color(0xFFFF453A) : p.textSecondary,
                        size: 11.5,
                        weight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 6),
                GestureDetector(
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() => _safeSearch = !_safeSearch);
                    if (_queryCtrl.text.trim().isNotEmpty) _search(_queryCtrl.text);
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: _safeSearch ? p.green.withValues(alpha: 0.16) : p.fill,
                      borderRadius: BorderRadius.circular(8),
                      border: Border.all(
                        color: _safeSearch ? p.green : p.hairline,
                      ),
                    ),
                    child: Text(
                      _safeSearch ? 'Safe: On' : 'Safe: Off',
                      style: musicStyle(
                        color: _safeSearch ? p.green : p.textSecondary,
                        size: 11.5,
                        weight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 6),
                GestureDetector(
                  onTap: () {
                    HapticFeedback.selectionClick();
                    setState(() => _hindiFilter = !_hindiFilter);
                    if (_queryCtrl.text.trim().isNotEmpty) _search(_queryCtrl.text);
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: _hindiFilter ? const Color(0x28FF9F0A) : p.fill,
                      borderRadius: BorderRadius.circular(8),
                      border: Border.all(
                        color: _hindiFilter ? const Color(0xFFFF9F0A) : p.hairline,
                      ),
                    ),
                    child: Text(
                      _hindiFilter ? 'Hindi: On' : 'Hindi: Off',
                      style: musicStyle(
                        color: _hindiFilter ? const Color(0xFFFF9F0A) : p.textSecondary,
                        size: 11.5,
                        weight: FontWeight.w700,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 16),
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 0, 20, 10),
            child: Text(
              showingCurated
                  ? 'Featured Open-Source, LLMs & ISOs'
                  : '${_results.length} results · ${_detectedIntent.label}${_filteredAdult > 0 ? ' · $_filteredAdult hidden' : ''}',
              style: musicStyle(color: p.text, size: 17.5, weight: FontWeight.w800, tracking: -0.3),
            ),
          ),
          if (_searchError != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 12),
              child: Container(
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: p.isDark ? p.card : p.groupedBg,
                  borderRadius: BorderRadius.circular(14),
                ),
                child: Text(_searchError!, style: musicStyle(color: p.textSecondary, size: 13)),
              ),
            ),
          if (_searching)
            Padding(
              padding: const EdgeInsets.all(28),
              child: Center(
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(
                        strokeWidth: 2.2,
                        valueColor: AlwaysStoppedAnimation<Color>(p.accent),
                      ),
                    ),
                    const SizedBox(width: 14),
                    Flexible(
                      child: Text(
                        'Searching…',
                        style: musicStyle(color: p.textSecondary, size: 13),
                      ),
                    ),
                  ],
                ),
              ),
            )
          else ...[
            for (final item in items) _buildCard(item, p),
            if (canLoadMore)
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 4, 20, 12),
                child: GestureDetector(
                  onTap: _loadMore,
                  child: Container(
                    padding: const EdgeInsets.symmetric(vertical: 14),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: p.isDark ? p.card : p.groupedBg,
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: p.hairline),
                    ),
                    child: Text(
                      _loadingMore
                          ? 'Loading next 100 results…'
                          : 'Load More Results (${_archiveTotal - _archiveLoaded} more available)',
                      style: musicStyle(color: p.accent, size: 13, weight: FontWeight.w800),
                    ),
                  ),
                ),
              ),
          ],
            ],
          ),
        ),
        if (_confirmItem != null)
          Positioned.fill(
            child: AppleModalSheet(
              onDismiss: () => setState(() => _confirmItem = null),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          'Pre-Download Check Warning',
                          style: musicStyle(color: const Color(0xFFFF9F0A), size: 19, weight: FontWeight.w800),
                        ),
                      ),
                      GestureDetector(
                        onTap: () => setState(() => _confirmItem = null),
                        child: Padding(
                          padding: const EdgeInsets.all(6),
                          child: AMGlyph(AMIcon.close, size: 17, color: p.textSecondary),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  Text(
                    _confirmItem!.title,
                    style: musicStyle(color: p.text, size: 14.5, weight: FontWeight.w700),
                  ),
                  const SizedBox(height: 6),
                  Text(
                    _confirmItem!.warnings.join(' · '),
                    style: musicStyle(color: p.textSecondary, size: 13.5, height: 1.35),
                  ),
                  const SizedBox(height: 16),
                  Row(
                    children: [
                      Expanded(
                        child: AppleButton(
                          label: 'Cancel',
                          color: p.fill,
                          textColor: p.text,
                          expand: true,
                          onTap: () => setState(() => _confirmItem = null),
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: AppleButton(
                          label: 'Download Anyway',
                          color: const Color(0xFFFF9F0A),
                          textColor: const Color(0xFF000000),
                          expand: true,
                          onTap: () {
                            final it = _confirmItem!;
                            setState(() => _confirmItem = null);
                            _downloadDirect(it);
                          },
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }

  Widget _buildCard(DiscoverItem item, MusicPalette p) {
    final busy = _downloadingIds.contains(item.id);
    final expanded = _expandedId == item.id;
    final peerText = switch (item.health) {
      HealthStatus.healthy || HealthStatus.lowPeers => '↑${item.seeders} seed · ↓${item.leechers} peer',
      HealthStatus.dead => '0 seeders (stalled)',
      HealthStatus.webSeed => 'HTTP web-seed',
      HealthStatus.unknown => 'Peers unverified',
    };
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 0, 20, 10),
      child: GestureDetector(
        onTap: () => setState(() => _expandedId = expanded ? null : item.id),
        child: Container(
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: p.isDark ? p.card : p.groupedBg,
            borderRadius: BorderRadius.circular(16),
            border: item.health == HealthStatus.dead
                ? Border.all(color: const Color(0x66FF453A))
                : null,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _buildPoster(item),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                item.title,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: musicStyle(color: p.text, size: 14, weight: FontWeight.w700),
                              ),
                            ),
                            const SizedBox(width: 6),
                            Container(
                              padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
                              decoration: BoxDecoration(
                                color: item.health.color.withValues(alpha: 0.16),
                                borderRadius: BorderRadius.circular(999),
                              ),
                              child: Text(
                                '${item.health.label} · ${item.score}',
                                style: musicStyle(color: item.health.color, size: 10, weight: FontWeight.w800),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 3),
                        Text(
                          item.subtitle,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: musicStyle(color: p.textSecondary, size: 11.8, height: 1.25),
                        ),
                        const SizedBox(height: 5),
                        Text(
                          [
                            item.category,
                            peerText,
                            if (item.sizeLabel.isNotEmpty) item.sizeLabel,
                            if (item.downloads > 0) '${item.downloads} dl',
                            if (item.creator.isNotEmpty) item.creator,
                            if (item.year.isNotEmpty) item.year,
                            item.source,
                          ].join(' · '),
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: musicStyle(color: p.textTertiary, size: 10.5, weight: FontWeight.w600),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 8),
                  GestureDetector(
                    onTap: () {
                      if (item.warnings.isEmpty) {
                        _downloadDirect(item);
                      } else {
                        HapticFeedback.mediumImpact();
                        setState(() => _confirmItem = item);
                      }
                    },
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 8),
                      decoration: BoxDecoration(
                        color: busy
                            ? p.fill
                            : (item.warnings.isNotEmpty ? const Color(0xFFFF9F0A) : p.accent),
                        borderRadius: BorderRadius.circular(999),
                      ),
                      child: Text(
                        busy ? '…' : (item.warnings.isNotEmpty ? 'Check' : 'Get'),
                        style: musicStyle(
                          color: busy
                              ? p.textSecondary
                              : (item.warnings.isNotEmpty
                                  ? const Color(0xFF000000)
                                  : const Color(0xFFFFFFFF)),
                          size: 12,
                          weight: FontWeight.w800,
                        ),
                      ),
                    ),
                  ),
                ],
              ),
              if (item.formatTags.isNotEmpty || item.warnings.isNotEmpty) ...[
                const SizedBox(height: 8),
                Wrap(
                  spacing: 6,
                  runSpacing: 4,
                  children: [
                    for (final tag in item.formatTags)
                      Container(
                        padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
                        decoration: BoxDecoration(
                          color: p.fill,
                          borderRadius: BorderRadius.circular(6),
                        ),
                        child: Text(
                          tag,
                          style: musicStyle(color: p.textSecondary, size: 10, weight: FontWeight.w700),
                        ),
                      ),
                    for (final w in item.warnings)
                      Container(
                        padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
                        decoration: BoxDecoration(
                          color: const Color(0x26FF9F0A),
                          borderRadius: BorderRadius.circular(6),
                        ),
                        child: Text(
                          '⚠ $w',
                          style: musicStyle(color: const Color(0xFFFF9F0A), size: 10, weight: FontWeight.w700),
                        ),
                      ),
                  ],
                ),
              ],
              if (expanded) ...[
                const SizedBox(height: 10),
                Container(height: 1, color: p.hairline),
                const SizedBox(height: 8),
                Text(
                  item.fullDescription,
                  style: musicStyle(color: p.textSecondary, size: 12, height: 1.35),
                ),
                if (item.infoHash != null) ...[
                  const SizedBox(height: 4),
                  Text(
                    'InfoHash: ${item.infoHash}',
                    style: musicStyle(color: p.textTertiary, size: 10.5, weight: FontWeight.w600),
                  ),
                ],
                if (item.health == HealthStatus.dead) ...[
                  const SizedBox(height: 4),
                  Text(
                    'Warning: 0 live seeders returned by open trackers — download may stall unless web-seeds respond.',
                    style: musicStyle(color: const Color(0xFFFF453A), size: 11, weight: FontWeight.w600),
                  ),
                ],
              ],
            ],
          ),
        ),
      ),
    );
  }
}
