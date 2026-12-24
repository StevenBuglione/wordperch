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
  bool get rearranged => stored != HomeRows.read(null).stored;
  static const _phone = [
    'catchup',
    'series',
    'upnext',
    'borrowed',
    'short',
    'also',
    'authors',
    'because',
    'season',
    'recent',
    'shelf',
  ];
  HomeRows arranged({required bool phone}) {
    final usual = visible.keys.join(',') == labels.keys.join(',');
    return phone && usual
        ? HomeRows._({for (final id in _phone) id: visible[id]!})
        : this;
  }

  Iterable<String> get phoneLayout sync* {
    for (final key in visible.keys) {
      if (visible[key]!) {
        if (key == 'season') yield 'lead';
        yield key;
      }
      if (key == 'upnext') yield 'personal';
      if (key == 'short') yield 'highlight';
    }
    yield 'week';
  }

  HomeRows show(String id, bool value) => HomeRows._({...visible, id: value});
  HomeRows first(String id) => HomeRows._({id: visible[id]!, ...visible});
  Iterable<String> get shown => visible.keys.where((key) => visible[key]!);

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
