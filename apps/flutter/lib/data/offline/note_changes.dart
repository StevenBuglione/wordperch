import 'package:uuid/uuid.dart';

import '../api.dart';
import 'storage.dart';
import 'replay.dart';

String _uuid() => const Uuid().v4();
String _body(Json op) =>
    ((op['input'] as Json?)?['body'] ?? op['body'] ?? '') as String;

bool validNote(Json op) {
  if (op['id'] is! String ||
      op['bookId'] is! String ||
      (op['operation'] != null && op['operation'] is! String) ||
      (op['expectedRevision'] != null && op['expectedRevision'] is! int) ||
      (op['attempted'] != null && op['attempted'] is! bool) ||
      (op['conflict'] != null && op['conflict'] is! bool)) {
    return false;
  }
  final input = op['input'];
  return switch (op['kind']) {
    'delete' => true,
    'change' => op['body'] is String,
    'add' =>
      input is Json &&
          input['id'] == op['id'] &&
          input['href'] is String &&
          input['start'] is int &&
          input['end'] is int &&
          input['quote'] is String &&
          (input['body'] == null || input['body'] is String) &&
          (input['chapter'] == null || input['chapter'] is int),
    _ => false,
  };
}

mixin NoteChanges on Replay {
  List<Json> get waiting => storage.items;
  Json? conflict(String id) =>
      waiting.where((v) => v['id'] == id && v['conflict'] == true).firstOrNull;
  bool contains(String id) => waiting.any((v) => v['id'] == id);

  Future<void> _mutate(bool Function(List<Json>) action) async {
    final stored = await storage.update((list) => active && action(list));
    changes();
    if (!stored) throw const StorageFailure();
  }

  Future<void> add(String book, Json input, {bool attempted = false}) =>
      _mutate((list) {
        final id = input['id'] as String;
        final existing = list.where((v) => v['id'] == id).firstOrNull;
        if (existing != null) {
          return existing['kind'] == 'add' &&
              existing['bookId'] == book &&
              same.equals(existing['input'], input);
        }
        list.add({
          'kind': 'add',
          'bookId': book,
          'id': id,
          'input': input,
          if (attempted) 'attempted': true,
          'operation': _uuid(),
        });
        return true;
      });
  Future<void> change(
    String book,
    String id,
    String body,
    int revision,
    String previous, {
    bool conflict = false,
  }) => _mutate((list) {
    final last = list.lastIndexWhere((v) => v['id'] == id);
    final latest = last == -1 ? null : list[last];
    if (latest?['kind'] == 'delete') return false;
    final coalesce =
        latest != null &&
        !conflict &&
        latest['attempted'] != true &&
        latest['conflict'] != true &&
        previous == _body(latest);
    if (coalesce && latest['kind'] == 'add') {
      list[last] = {
        ...latest,
        'input': {...latest['input'] as Json, 'body': body},
        'operation': _uuid(),
      };
      return true;
    }
    if (coalesce) list.removeAt(last);
    list.add({
      'kind': 'change',
      'bookId': book,
      'id': id,
      'body': body,
      'expectedRevision': coalesce
          ? latest['expectedRevision'] ?? revision
          : revision,
      if (conflict) 'conflict': true,
      'operation': _uuid(),
    });
    return true;
  });
  Future<void> delete(String book, String id, String previous) =>
      _mutate((list) {
        final latest = list.where((v) => v['id'] == id).lastOrNull;
        if (latest != null &&
            latest['kind'] != 'delete' &&
            _body(latest) != previous) {
          return false;
        }
        final unsent = list.any(
          (v) => v['id'] == id && v['kind'] == 'add' && v['attempted'] != true,
        );
        list.removeWhere((v) => v['id'] == id);
        if (!unsent) {
          list.add({
            'kind': 'delete',
            'bookId': book,
            'id': id,
            'operation': _uuid(),
          });
        }
        return true;
      });
  Future<void> resolve(Json expected, {int? mineAt}) async {
    await _mutate((list) {
      final index = list.indexWhere(
        (v) => v['id'] == expected['id'] && v['conflict'] == true,
      );
      if (index == -1 || !same.equals(expected, list[index])) return false;
      if (mineAt == null) {
        list.removeAt(index);
      } else {
        list[index] = {
          ...list[index],
          'expectedRevision': mineAt,
          'conflict': false,
          'operation': _uuid(),
        };
      }
      return true;
    });
    sync();
  }
}
