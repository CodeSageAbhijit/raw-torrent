import 'dart:convert';
import 'dart:io';

class UpdateInfo {
  final String version;
  final String apkUrl;
  final String sha256Url;
  const UpdateInfo({
    required this.version,
    required this.apkUrl,
    required this.sha256Url,
  });
}

/// Hardened, non-blocking GitHub Releases update checker for Android.
/// Enforces HTTPS + allowed GitHub hosts + mandatory `android-sha256.txt`.
class AppUpdater {
  static const currentVersion = '0.2.2';
  static const _apiUrl =
      'https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest';
  static const _allowedHosts = {
    'github.com',
    'objects.githubusercontent.com',
    'release-assets.githubusercontent.com',
  };

  static bool isAllowedUrl(String raw) {
    final uri = Uri.tryParse(raw.trim());
    return uri != null &&
        uri.scheme == 'https' &&
        _allowedHosts.contains(uri.host.toLowerCase());
  }

  static List<int> _parseSemver(String raw) {
    final clean = raw.trim().replaceFirst(RegExp(r'^[vV]'), '');
    final parts = clean.split('.').map((p) {
      final m = RegExp(r'^\d+').firstMatch(p);
      return m == null ? 0 : int.tryParse(m.group(0)!) ?? 0;
    }).toList();
    while (parts.length < 3) {
      parts.add(0);
    }
    return parts.take(3).toList();
  }

  static bool isNewer(String latest, String current) {
    final a = _parseSemver(latest);
    final b = _parseSemver(current);
    for (var i = 0; i < 3; i++) {
      if (a[i] > b[i]) return true;
      if (a[i] < b[i]) return false;
    }
    return false;
  }

  static Future<UpdateInfo?> checkForUpdate() async {
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 10);
    try {
      final req = await client.getUrl(Uri.parse(_apiUrl));
      req.headers.set(HttpHeaders.userAgentHeader, 'RawTorrent-Updater/$currentVersion');
      final res = await req.close().timeout(const Duration(seconds: 10));
      if (res.statusCode != 200) return null;
      final body = await res.transform(utf8.decoder).join();
      final json = jsonDecode(body) as Map<String, dynamic>;
      final tag = (json['tag_name'] as String?) ?? '';
      if (tag.isEmpty || !isNewer(tag, currentVersion)) return null;

      String? apkUrl;
      String? shaUrl;
      final assets = (json['assets'] as List<dynamic>? ?? []);
      for (final a in assets) {
        if (a is! Map<String, dynamic>) continue;
        final name = ((a['name'] as String?) ?? '').toLowerCase();
        final url = (a['browser_download_url'] as String?) ?? '';
        if (url.isEmpty || !isAllowedUrl(url)) continue;
        if (name == 'android-sha256.txt') {
          shaUrl = url;
        } else if (name.endsWith('.apk') && apkUrl == null) {
          apkUrl = url;
        }
      }
      if (apkUrl == null || shaUrl == null) return null;
      return UpdateInfo(version: tag, apkUrl: apkUrl, sha256Url: shaUrl);
    } catch (_) {
      return null;
    } finally {
      client.close(force: true);
    }
  }
}
