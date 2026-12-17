import '../data/api/models.g.dart' as wire;

class ReaderFont {
  ReaderFont(wire.ReaderFont data)
    : id = data.id,
      family = data.family,
      style = data.style,
      weight = data.weight ?? 400,
      italic = data.italic == true,
      size = data.size,
      sha = data.sha256,
      scripts = data.scripts ?? const [];
  final String id, family, style, sha;
  final List<String> scripts;
  final bool italic;
  final int weight, size;
}

class FontCatalog {
  FontCatalog(wire.ReaderFonts raw)
    : maxFonts = raw.maxFonts ?? 40,
      maxTotalBytes = raw.maxTotalBytes ?? 200 * 1024 * 1024,
      faces = [...?raw.fonts?.map(ReaderFont.new)] {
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
