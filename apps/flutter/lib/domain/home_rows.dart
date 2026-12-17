/// Reads the device's existing home.rows value. Unknown rows from another
/// version don't displace known ones, and missing keys use the default shelf order.
class HomeRows {
  static const labels = {
    'also': 'Continue reading',
    'upnext': 'Up next',
    'borrowed': 'Borrowed',
    'recent': 'Recently added',
    'catchup': 'Catch up',
    'series': 'Next in your series',
    'authors': 'Unread from authors you finish',
    'short': 'Short reads for tonight',
    'shelf': 'Back on your shelf',
    'because': 'Because you read',
    'season': 'Seasonal and themed',
  };
  HomeRows._(this.visible);
  factory HomeRows.read(String? value) {
    final rows = <String, bool>{};
    for (final part in (value ?? '').split(',')) {
      final key = part.trim();
      final id = key.startsWith('-') ? key.substring(1) : key;
      if (labels.containsKey(id)) {
        rows.putIfAbsent(id, () => !key.startsWith('-'));
      }
    }
    for (final id in labels.keys) {
      rows.putIfAbsent(id, () => true);
    }
    return HomeRows._(Map.unmodifiable(rows));
  }
  final Map<String, bool> visible;
  String get stored =>
      visible.entries.map((e) => e.value ? e.key : '-${e.key}').join(',');
  HomeRows show(String id, bool value) => HomeRows._({...visible, id: value});
  HomeRows first(String id) => HomeRows._({id: visible[id]!, ...visible});
  Iterable<String> get shown => visible.keys.where((key) => visible[key]!);

  /// A leading seasonal rail follows reading. Personal rows have a stable
  /// position even when the reader has hidden Up next.
  Iterable<String> get layout sync* {
    var lead = visible['season'] == true, personal = true;
    for (final key in shown) {
      if (lead && key != 'catchup' && key != 'also') {
        yield 'lead';
        lead = false;
      }
      if (visible['upnext'] != true && key == 'recent') {
        yield 'personal';
        personal = false;
      }
      yield key;
      if (key == 'upnext') {
        yield 'personal';
        personal = false;
      }
    }
    if (lead) yield 'lead';
    if (personal) yield 'personal';
  }
}
