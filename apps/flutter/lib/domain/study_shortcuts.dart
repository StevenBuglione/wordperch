import 'wire_values.dart';

enum CatchUpAsk { recap, cast }

bool placedPassage(Json item) {
  final anchor = item['href'] as String? ?? '';
  final at = anchor.lastIndexOf('#');
  return {'note', 'highlight'}.contains(item['kind']) &&
      (item['revision'] as int? ?? 0) > 0 &&
      (item['id'] as String? ?? '').trim().isNotEmpty &&
      (item['bookId'] as String? ?? '').trim().isNotEmpty &&
      (item['quote'] as String? ?? '').trim().isNotEmpty &&
      at > 0 &&
      anchor.substring(0, at).trim().isNotEmpty &&
      (int.tryParse(anchor.substring(at + 1), radix: 10) ?? -1) >= 0;
}

bool anchoredElsewhere(Json note) => note['placement'] != null;
