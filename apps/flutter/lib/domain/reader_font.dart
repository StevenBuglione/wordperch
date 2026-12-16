class ReaderFont {
  ReaderFont.fromJson(Map<String, dynamic> data)
    : id = data['id'] as String,
      family = data['family'] as String,
      style = data['style'] as String,
      weight = (data['weight'] as int?) ?? 400,
      italic = data['italic'] == true,
      size = data['size'] as int,
      sha = data['sha256'] as String,
      scripts = (data['scripts'] as List? ?? []).cast<String>();
  final String id, family, style, sha;
  final List<String> scripts;
  final bool italic;
  final int weight, size;
}

class FontCatalog {
  FontCatalog(Map<String, dynamic> raw)
    : maxFonts = raw['maxFonts'] as int? ?? 40,
      maxTotalBytes = raw['maxTotalBytes'] as int? ?? 200 * 1024 * 1024,
      faces = (raw['fonts'] as List? ?? [])
          .cast<Map<String, dynamic>>()
          .map(ReaderFont.fromJson)
          .toList() {
    faces.sort((a, b) {
      final name = a.family.toLowerCase().compareTo(b.family.toLowerCase());
      if (name != 0) return name;
      if (a.italic != b.italic) return a.italic ? 1 : -1;
      return a.weight.compareTo(b.weight);
    });
    for (final face in faces) {
      (families[face.family] ??= []).add(face);
    }
  }
  static const maxFileBytes = 10 * 1024 * 1024;
  final int maxFonts, maxTotalBytes;
  final List<ReaderFont> faces;
  final families = <String, List<ReaderFont>>{};
  int get used => faces.fold(0, (sum, f) => sum + f.size);

  /// A saved name may now belong to someone else's replacement typeface.
  /// Follow original file IDs across renames and fall back if all disappeared.
  String current(String choice) {
    if (!choice.startsWith('font:')) return choice;
    final parts = choice.split('|');
    if (parts.length < 2 || parts[1].isEmpty) return parts.first;
    for (final id in parts[1].split(',')) {
      final face = faces.where((f) => f.id == id).firstOrNull;
      if (face != null) return 'font:${face.family}';
    }
    return 'newsreader';
  }

  String stamp(String choice) {
    if (!choice.startsWith('font:')) return choice;
    final resolved = current(choice);
    if (!resolved.startsWith('font:')) return resolved;
    final group = families[resolved.substring(5)];
    if (group == null) return choice;
    return '$resolved|${group.map((f) => f.id).join(',')}';
  }
}
