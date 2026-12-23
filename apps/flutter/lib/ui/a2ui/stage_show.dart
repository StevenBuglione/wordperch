import 'dart:convert';

import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:flutter/widgets.dart';

import '../../domain/stage_event.dart';
import 'stage_catalog.dart';

typedef StageAsk = ({String text, List<({String id, String text})> choices});

class StagePicture {
  StagePicture(this.id, this._surface, this.event);
  final String id;
  final SurfaceModel<ComponentImplementation> _surface;
  StageEvent event;
  Map<String, Object?> sent = {};
  String get kind => _surface.componentsModel.get('root')?.type ?? '';
  final messages = <Map<String, Object?>>[];

  Widget get view => A2uiSurface(key: ObjectKey(_surface), surface: _surface);
}

class StageShow extends ChangeNotifier {
  StageShow() {
    _processor.model.onSurfaceCreated.subscribe(
      (surface) => _surfaces[surface.id] = surface,
    );
    _processor.model.onError.subscribe((error) {
      debugPrint('Stage: ${error.message}');
      _broken = true;
    });
  }
  final _processor = MessageProcessor<ComponentImplementation>(
    catalogs: [stageCatalog],
  );
  final _surfaces = <String, SurfaceModel<ComponentImplementation>>{};
  final moments = <StagePicture>[];
  StagePicture? live;
  StagePicture? previous;
  String? carry;
  bool expecting = false, _broken = false;
  int _made = 0;
  int? looking;

  StagePicture? get shown => switch (looking) {
    final int at when at < moments.length => moments[at],
    _ => live,
  };

  void look(int? at) {
    looking = at != null && at < moments.length ? at : null;
    notifyListeners();
  }

  StageAsk? get ask => switch (live?.sent['ask']) {
    {'text': final String text, 'choices': final List<Object?> rows} => (
      text: text,
      choices: [
        for (final row in rows)
          if (row case {'id': final String id, 'text': final String words})
            (id: id, text: words),
      ],
    ),
    _ => null,
  };

  List<StageEvent> kept({int most = 6}) {
    final last = <String, StagePicture>{};
    for (final picture in [...moments, ?live]) {
      last
        ..remove(picture.id)
        ..[picture.id] = picture;
    }
    return [
      for (final picture in last.values)
        StageEvent(
          answer: 0,
          at: 0,
          surface: picture.id,
          plain: picture.event.plain,
          source: picture.event.source,
          chapter: picture.event.chapter,
          quote: picture.event.quote,
          messages: [
            {
              'version': '1.0',
              'createSurface': {
                'surfaceId': picture.id,
                'catalogId': stageCatalogId,
                'components': [stageRoot(picture.kind)],
                'dataModel': {...picture.sent}..remove('ask'),
              },
            },
          ],
        ),
    ].reversed.take(most).toList().reversed.toList();
  }

  void answered() {
    final now = live;
    if (now == null) return;
    now.sent = {...now.sent, 'ask': null};
    notifyListeners();
  }

  void apply(StageEvent event) {
    if (event.expected) {
      expecting = true;
      return notifyListeners();
    }
    if (event.failed) {
      expecting = false;
      if (live?.id == event.surface) _leave();
      return notifyListeners();
    }
    _broken = false;
    for (final message in event.messages) {
      if (message['deleteSurface'] != null) {
        if (live?.id == event.surface) _leave();
      } else if (message['createSurface']
          case final Map<Object?, Object?> body) {
        _create(event, body.cast<String, Object?>());
      } else if (message['updateDataModel']
          case final Map<Object?, Object?> body) {
        _change(event, body.cast<String, Object?>());
      }
      if (_broken) {
        expecting = false;
        break;
      }
    }
    notifyListeners();
  }

  void _create(StageEvent event, Map<String, Object?> body) {
    expecting = false;
    final kind = _kind(body);
    if (kind == null) return;
    looking = null;
    final data = switch (body['dataModel']) {
      final Map<Object?, Object?> rows => rows.cast<String, Object?>(),
      _ => <String, Object?>{},
    };
    final now = live;
    if (now != null && now.id == event.surface && now.kind == kind) {
      now.event = event;
      for (final key in {...now.sent.keys, ...data.keys}) {
        if (_same(now.sent[key], data[key])) continue;
        _put(now, key, data[key]);
      }
      now
        ..sent = data
        ..messages.clear()
        ..messages.addAll(event.messages);
      return;
    }
    final key = '${event.surface}~${_made++}';
    _send('createSurface', {
      ...body,
      'surfaceId': key,
      'catalogId': stageCatalogId,
    });
    final surface = _surfaces[key];
    if (surface == null || _broken) {
      _broken = true;
      return;
    }
    if (now != null) moments.add(now);
    previous = now;
    carry = event.from;
    live = StagePicture(event.surface, surface, event)
      ..sent = data
      ..messages.addAll(event.messages);
  }

  void _change(StageEvent event, Map<String, Object?> body) {
    final now = live;
    if (now == null || now.id != event.surface) return;
    final path = '${body['path']}'.replaceFirst('/', '');
    now
      ..event = event
      ..sent = {...now.sent, path.split('/').first: body['value']};
    _put(now, path, body['value']);
  }

  void _put(StagePicture picture, String path, Object? value) => _send(
    'updateDataModel',
    {'surfaceId': picture._surface.id, 'path': '/$path', 'value': value},
  );

  void _send(String kind, Map<String, Object?> body) =>
      _processor.processMessages([
        {'version': '1.0', kind: body},
      ]);

  void _leave({bool keep = true}) {
    final now = live;
    if (now == null) return;
    if (keep) moments.add(now);
    previous = now;
    carry = null;
    live = null;
  }

  static String? _kind(Map<String, Object?> body) {
    if (body['catalogId'] != stageCatalogId) return null;
    final rows = body['components'];
    if (rows is! List) return null;
    for (final row in rows) {
      if (row case {
        'id': 'root',
        'component': final String kind,
      } when stageProps.containsKey(kind)) {
        return kind;
      }
    }
    return null;
  }

  static bool _same(Object? a, Object? b) => jsonEncode(a) == jsonEncode(b);

  @override
  void dispose() {
    _processor.dispose();
    super.dispose();
  }
}
