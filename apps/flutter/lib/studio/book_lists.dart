import '../data/api.dart';

class SampleBookLists {
  SampleBookLists(this.books, this.places);

  final List<Json> books;
  final Map<String, Json> places;
  final _marks = <String, Json>{};
  final _groups = <String, Json>{};
  final _members = <String, Set<String>>{};
  final _original = <String, int>{};

  bool includes(String? shelf, Json book) =>
      shelf == null || _members[shelf]?.contains(book['id']) == true;
  bool visible(Json book) => _marks[book['id']]?['hidden'] != true;
  bool queued(Json book) => _marks[book['id']]?['next'] == true;
  Json _summary(String id, String? book) {
    final group = _groups[id]!;
    final members = _members[id]!;
    final list = group.containsKey('title');
    return {
      ...group,
      if (list) ...{
        'count': members.length,
        'has': members.contains(book),
      } else ...{
        'books': members.length,
        'holds': members.contains(book),
      },
    };
  }

  String _create(String title, {required bool list}) {
    final id = 'studio-${_groups.length + 1}';
    _groups[id] = {
      'id': id,
      if (list)
        'title': title
      else ...{
        'name': title,
        'kind': 'collection',
        'mine': true,
      },
    };
    _members[id] = {};
    return id;
  }

  Json lists(String? book) => {
    'lists': [
      for (final id in _groups.keys)
        if (_groups[id]!.containsKey('title')) _summary(id, book),
    ],
  };

  (int, Object?)? reply(
    String method,
    String path,
    Json input,
    String? book, {
    required bool display,
    required bool signedOut,
  }) {
    final parts = path.split('/');
    if (parts.length < 2 || parts.first != 'me') return null;
    final area = parts[1];
    if (!['books', 'shelves', 'lists'].contains(area)) return null;
    final key = parts.elementAtOrNull(2);
    final field = parts.elementAtOrNull(3);
    if (area == 'books' && !['marks', 'start-over', 'lists'].contains(field)) {
      return null;
    }
    if (signedOut ||
        display &&
            (area == 'lists' ||
                field == 'lists' ||
                area == 'shelves' && method != 'GET')) {
      return (403, null);
    }
    if (area == 'books') {
      final item = books.where((v) => v['id'] == key).firstOrNull;
      if (item == null || key == null) return (404, null);
      if (field == 'lists') {
        if (method == 'POST') {
          final name = (input['title'] as String?)?.trim();
          final id =
              input['listId']?.toString() ??
              (name == null || name.isEmpty ? null : _create(name, list: true));
          if (_groups[id]?['title'] == null) return (404, null);
          _members[id]!.add(key);
        } else if (method == 'DELETE' && parts.length == 5) {
          if (_groups[parts.last]?['title'] == null) return (404, null);
          _members[parts.last]!.remove(key);
        } else {
          return (405, null);
        }
        return (200, lists(key));
      }
      final marks = _marks.putIfAbsent(
        key,
        () => {'finished': item['status'] == 'finished'},
      );
      final progress = _original.putIfAbsent(
        key,
        () => item['progressPercent'] as int,
      );
      if (field == 'start-over') {
        if (method != 'POST') return (405, null);
        places.remove(key);
        _original[key] = 0;
        marks['finished'] = false;
        item.addAll({
          'status': 'unread',
          'progressPercent': 0,
          'wordsLeft': item['words'],
          'minutesLeft': item['minutes'],
        });
        return (204, null);
      }
      if (method == 'PUT') {
        for (final k in ['hidden', 'finished', 'next']) {
          if (input[k] case final bool value) marks[k] = value;
        }
        if (input['rating'] case final String rating) marks['rating'] = rating;
        if (input['finished'] case final bool done) {
          final percent = done
              ? 100
              : progress == 100
              ? 0
              : progress;
          item['progressPercent'] = percent;
          item['status'] = done
              ? 'finished'
              : percent == 0
              ? 'unread'
              : 'reading';
        }
      } else if (method != 'GET') {
        return (405, null);
      }
      return (200, marks);
    }

    if (area == 'lists') {
      if (method != 'GET') return (405, null);
      if (key == null) return (200, lists(book));
      if (_groups[key]?['title'] == null) return (404, null);
      return (
        200,
        {
          ..._groups[key]!,
          'books': books.where((b) => includes(key, b)).toList(),
        },
      );
    }
    if (key == null) {
      if (method == 'GET') {
        return (
          200,
          {
            'mine': [
              for (final id in _groups.keys)
                if (_groups[id]!.containsKey('kind')) _summary(id, book),
            ],
            'shared': <Json>[],
          },
        );
      }
      if (method == 'POST' && input['kind'] == 'collection') {
        final id = _create(input['name'] as String, list: false);
        return (200, _summary(id, book));
      }
      return null;
    }
    if (_groups[key]?['kind'] != 'collection') return null;
    if (method == 'POST' && field == 'books') {
      final ids = books.map((b) => b['id']).toSet();
      final members = _members[key]!;
      for (final name in ['add', 'remove']) {
        for (final id in input[name] as List? ?? const []) {
          if (id is String && ids.contains(id)) {
            if (name == 'add') {
              members.add(id);
            } else {
              members.remove(id);
            }
          }
        }
      }
    } else if (method != 'GET') {
      return null;
    }
    return (200, _summary(key, book));
  }
}
