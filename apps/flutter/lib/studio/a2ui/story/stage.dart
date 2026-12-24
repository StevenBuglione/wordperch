import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:material_ui/material_ui.dart';

import '../../../ui/a2ui/story_catalog.dart';

typedef StoryData = Map<String, Object?>;

class StoryStage {
  StoryStage(this.kind, StoryData data, {this.act}) {
    _processor.model.onSurfaceCreated.subscribe((made) => _surface = made);
    _processor.model.onError.subscribe(
      (error) => throw StateError(error.message),
    );
    _processor.model.onAction.subscribe(
      (action) => act?.call(action.name, action.context['touched']),
    );
    _send('createSurface', {
      'surfaceId': kind,
      'catalogId': bookStoryCatalogId,
      'dataModel': {for (final key in bookStoryProps[kind]!) key: data[key]},
      'components': bookStoryRoot(kind),
    });
  }
  final String kind;
  final void Function(String name, Object? touched)? act;
  final _processor = MessageProcessor<ComponentImplementation>(
    catalogs: [bookStoryCatalog],
  );
  SurfaceModel<ComponentImplementation>? _surface;

  Widget get view => A2uiSurface(surface: _surface!);

  Object? read(String key) => _surface?.dataModel.get('/$key');

  void put(String key, Object? value) => _send('updateDataModel', {
    'surfaceId': kind,
    'path': '/$key',
    'value': value,
  });

  void _send(String kind, StoryData body) => _processor.processMessages([
    {'version': '1.0', kind: body},
  ]);

  void dispose() => _processor.dispose();
}
