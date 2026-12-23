import 'dart:typed_data';

import 'package:flutter/foundation.dart' show listEquals;
import '../data/api.dart';

class SamplePlugins {
  static final _sample = 'studio-palette'.codeUnits;
  static Future<Uint8List> pick() async => Uint8List.fromList(_sample);
  static const _entry = {
    'id': 'palette',
    'name': 'Cover colors',
    'version': '1.0',
    'publisher': 'Studio',
    'description': 'Preview the colors of a book cover.',
    'permissions': ['library:read'],
  };
  final installed = <Json>[
    {
      'id': 'book',
      'name': 'Catalog',
      'status': 'AWAITING_APPROVAL',
      'permissions': ['text:read'],
    },
  ];
  final registries = <Json>[];
  bool _used = true;
  Json get _reader => {..._entry, 'on': _used};

  Json? forReader(String method, String path, Json body) {
    switch ((method, path)) {
      case ('GET', 'me/plugins'):
        return {
          'plugins': [_reader],
        };
      case ('PUT', 'me/plugins/palette'):
        _used = body['on'] == true;
        return _reader;
      default:
        return null;
    }
  }

  int _next = 0;
  bool _developer = false;
  Json _list() => {
    'plugins': installed,
    'developer': {'on': _developer},
  };
  void _install() {
    if (!installed.any((p) => p['id'] == _entry['id'])) {
      installed.insert(0, {..._entry, 'status': 'AWAITING_APPROVAL'});
    }
  }

  bool upload(List<int> bytes) {
    if (!listEquals(_sample, bytes)) return false;
    _install();
    return true;
  }

  Json? reply(String method, String path, Object? input) {
    final parts = path.split('/');
    final id = parts.elementAtOrNull(2);
    if (parts[1] == 'plugin-developer') {
      if (method != 'PUT' || input is! Json) return null;
      _developer = input['on'] == true;
      return _list();
    }
    if (parts[1] == 'plugins') {
      if (id == null) return method == 'GET' ? _list() : null;
      final plugin = installed.where((p) => p['id'] == id).firstOrNull;
      if (plugin == null) return null;
      if (method == 'DELETE' && parts.length == 3) {
        installed.remove(plugin);
      } else if (method == 'POST' && parts.length == 4) {
        final next = switch ((plugin['status'], parts.last)) {
          ('AWAITING_APPROVAL', 'approve') ||
          ('DISABLED', 'enable') => 'ENABLED',
          ('ENABLED', 'disable') => 'DISABLED',
          _ => null,
        };
        if (next == null) return null;
        plugin['status'] = next;
      } else {
        return null;
      }
      return plugin;
    }
    if (id == null) {
      if (method == 'GET') return {'registries': registries};
      if (method != 'POST' || input is! Json) return null;
      final row = <String, dynamic>{
        'id': 'catalog-${++_next}',
        'label': input['label'],
        'url': input['url'],
        'keys': [
          {'id': 'Sample key'},
        ],
      };
      registries.add(row);
      return row;
    }
    final registry = registries.where((p) => p['id'] == id).firstOrNull;
    if (registry == null) return null;
    if (method == 'DELETE' && parts.length == 3) {
      registries.remove(registry);
      return registry;
    }
    if (method == 'GET' && parts.last == 'listing') {
      final found = installed.any((p) => p['id'] == _entry['id']);
      return {
        'plugins': [
          {..._entry, 'action': found ? 'installed' : 'install'},
        ],
      };
    }
    if (method == 'POST' &&
        parts.last == 'install' &&
        input is Json &&
        input['plugin'] == _entry['id']) {
      _install();
      return registry;
    }
    return null;
  }
}
