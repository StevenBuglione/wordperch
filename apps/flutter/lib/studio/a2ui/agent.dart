import 'dart:async';

import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:flutter/foundation.dart';

import '../../ui/a2ui/catalog.dart';

typedef Message = Map<String, Object?>;
typedef StorySurface = SurfaceModel<ComponentImplementation>;

Message part(String id, String component, [Message props = const {}]) => {
  'id': id,
  'component': component,
  ...props,
};
Message at(String path) => {'@path': path};
Message event(String name, [Message context = const {}]) => {
  'event': {'name': name, if (context.isNotEmpty) 'context': context},
};

class WireNote {
  const WireNote(this.outgoing, this.kind, this.detail);
  final bool outgoing;
  final String kind, detail;
}

class MockAgent extends ChangeNotifier {
  MockAgent() {
    processor.model.onSurfaceCreated.subscribe((surface) {
      surfaces[surface.id] = surface;
      notifyListeners();
    });
    processor.model.onSurfaceDeleted.subscribe((id) {
      surfaces.remove(id);
      notifyListeners();
    });
    processor.model.onAction.subscribe((action) {
      _note(true, 'action', '${action.name} ${action.context}');
      if (action.name == 'open') onOpen?.call('${action.context['scene']}');
      if (action.name == 'ask' && surfaces.containsKey('page')) {
        onOpen?.call(
          action.context['text'] == 'Remember it' ? 'deck' : 'living',
        );
      }
      onAction?.call(action.name, action.context);
    });
    processor.model.onError.subscribe(
      (error) => debugPrint('A2UI: ${error.message}'),
    );
  }

  final processor = MessageProcessor<ComponentImplementation>(
    catalogs: [storyCatalog],
  );
  final surfaces = <String, StorySurface>{};
  final wire = <WireNote>[];
  void Function(String name, Map<String, Object?> context)? onAction;
  void Function(String scene)? onOpen;
  bool _gone = false;
  bool get gone => _gone;

  Future<bool> wait(int ms) async {
    await Future<void>.delayed(Duration(milliseconds: ms));
    return !_gone;
  }

  void _note(bool outgoing, String kind, String detail) {
    wire.add(WireNote(outgoing, kind, detail));
    if (wire.length > 60) wire.removeAt(0);
    scheduleMicrotask(() {
      if (!_gone) notifyListeners();
    });
  }

  void send(String kind, Message body) {
    if (_gone) return;
    final parts = body['components'];
    _note(
      false,
      kind,
      parts is List
          ? parts.map((p) => (p as Message)['component']).join(', ')
          : '${body['path'] ?? body['surfaceId']}',
    );
    processor.processMessages([
      {'version': '1.0', kind: body},
    ]);
  }

  void open(String id, List<Message> components, [Message data = const {}]) =>
      send('createSurface', {
        'surfaceId': id,
        'catalogId': storyCatalogId,
        'dataModel': data,
        'components': components,
      });

  void update(String id, List<Message> components) =>
      send('updateComponents', {'surfaceId': id, 'components': components});

  void put(String id, String path, Object? value) =>
      send('updateDataModel', {'surfaceId': id, 'path': path, 'value': value});

  void close(String id) {
    if (surfaces.containsKey(id)) send('deleteSurface', {'surfaceId': id});
  }

  Future<void> stream(
    String id,
    List<Message> components, {
    int gap = 420,
  }) async {
    for (final component in components) {
      await Future<void>.delayed(Duration(milliseconds: gap));
      if (_gone || !surfaces.containsKey(id)) return;
      update(id, [component]);
    }
  }

  @override
  void dispose() {
    _gone = true;
    processor.dispose();
    super.dispose();
  }
}
