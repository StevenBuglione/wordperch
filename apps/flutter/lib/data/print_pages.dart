import 'offline/saved_copy.dart';
import 'dart:typed_data';
import '../domain/print_layout.dart';
import 'api.dart';
import 'catalog.dart';

class PrintPages {
  PrintPages(this.api, this.edition, {this.saved});
  final SavedCopy? saved;
  final Api api;
  final String edition;
  Map<String, String> path([int? index]) => {
    'edition': edition,
    if (index != null) 'page': '${index + 1}',
  };
  Future<PrintLayout> layout() async {
    final json = await layoutJson();
    return parseLayout(json);
  }

  Future<Json> layoutJson() async {
    if (saved != null) {
      return saved!.layout ?? (throw const ApiFailure(0, 'not_saved'));
    }
    return api.get(Operation.readerPdfLayout, path: path());
  }

  static PrintLayout parseLayout(Json json) {
    return PrintLayout(
      pages: [
        for (final p in (json['pages'] as List).cast<Json>())
          PrintedPage(
            p['href'] as String,
            p['offset'] as int,
            (p['width'] as num).toDouble(),
            (p['height'] as num).toDouble(),
          ),
      ],
      widths: (json['widths'] as List).cast<int>(),
      hasText: json['text'] == true,
      comic: json['comic'] == true,
      rtl: json['direction'] == 'rtl',
      series: json['series'] as String?,
    );
  }

  Future<Uint8List> image(int index, int width) async {
    if (saved != null) return saved!.image(index);
    final response = await api.call(
      Operation.readerPdfPage,
      path: path(index),
      query: {'width': '$width'},
    );
    if (response.bytes.isEmpty) throw const ApiFailure(502, 'missing_page');
    return response.bytes;
  }

  final _words = <int, Future<List<PrintedWord>>>{};
  Future<List<PrintedWord>> words(int index, String href) {
    if (_words.containsKey(index)) return _words[index]!;
    if (_words.length >= 12) _words.remove(_words.keys.first);
    return _words[index] = _readWords(index, href).onError((
      Object e,
      StackTrace trace,
    ) {
      _words.remove(index);
      Error.throwWithStackTrace(e, trace);
    });
  }

  Future<List<PrintedWord>> _readWords(int index, String href) async {
    final data = await api.get(Operation.readerPdfWords, path: path(index));
    if (data['href'] != href) throw const ApiFailure(409, 'edition_changed');
    return [
      for (final w in (data['words'] as List).cast<Json>())
        PrintedWord(
          w['start'] as int,
          w['end'] as int,
          (w['x'] as num).toDouble(),
          (w['y'] as num).toDouble(),
          (w['w'] as num).toDouble(),
          (w['h'] as num).toDouble(),
          w['text'] as String,
        ),
    ];
  }

  Future<({CatalogBook? book, List<int> skipped})> next(String id) async {
    final result = saved != null
        ? {'book': saved!.data['next']}
        : await api.get(Operation.readerNextIssue, path: {'id': id});
    final b = result['book'] as Json?;
    return (
      book: b == null ? null : CatalogBook.fromJson(b),
      skipped: (result['skipped'] as List? ?? []).cast<int>(),
    );
  }
}
