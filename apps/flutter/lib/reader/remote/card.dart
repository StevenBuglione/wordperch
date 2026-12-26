import 'dart:convert';

class TvCard {
  const TvCard(this.title, this.body, {this.note});
  final String title, body;
  final String? note;

  static const _title = 120, _note = 160, _body = 900;

  static String _short(String words, int most) {
    if (words.length <= most) return words;
    final space = words.lastIndexOf(' ', most);
    return '${words.substring(0, space > 0 ? space : most)}…';
  }

  String write() => jsonEncode({
    'title': _short(title, _title),
    'body': _short(body, _body),
    if (note case final said?) 'note': _short(said, _note),
  });

  static TvCard? read(String text) {
    try {
      return switch (jsonDecode(text)) {
        {'title': final String title, 'body': final String body} &&
            final Map<dynamic, dynamic> all =>
          TvCard(title, body, note: all['note'] as String?),
        _ => null,
      };
    } on Object catch (_) {
      return null;
    }
  }
}
