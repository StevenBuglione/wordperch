import 'package:uuid/uuid.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show RemoteCommandInput;
import 'catalog.dart';
import 'notes.dart';
import 'pairing.dart';

class RemoteNow {
  RemoteNow(this.data);
  final Json data;
  String get id => data['deviceId'] as String;
  String get name => data['device'] as String;
  String? get mode => data['mode'] as String?;
  bool get live => data['live'] == true;
  bool get playing => data['playing'] == true;
  String? get passage => data['passage'] as String?;
  bool get anchored =>
      reading &&
      passage != null &&
      passage!.isNotEmpty &&
      data['href'] != null &&
      data['passageStart'] != null &&
      data['passageEnd'] != null;
  bool get reading =>
      live && mode != null && mode != 'home' && data['bookId'] != null;
  CatalogBook get book => CatalogBook.fromJson({
    'id': data['bookId'],
    'title': data['title'] ?? '',
    'library': '',
  });
  String? get chapter => data['chapter'] as String?;
  String get label {
    if (!live) {
      return 'Not on right now. Turn the TV on and open WordPerch, and it shows here.';
    }
    if (!reading) {
      return 'On Home. Open a book on the TV, and you can follow it here.';
    }
    if (mode == 'pages') return 'Reading now';
    final text = mode == 'focus' ? 'Focus reading' : 'Listening';
    return playing ? text : '$text, paused';
  }

  Future<Annotation> note(Annotations notes, String body) {
    if (!anchored || body.trim().isEmpty) {
      throw const ApiFailure(400, 'invalid_anchor');
    }
    final start = data['passageStart'] as int;
    var count = ((data['passageEnd'] as int) - start)
        .clamp(0, passage!.length)
        .clamp(0, 4000);
    if (count > 0 && (passage!.codeUnitAt(count - 1) & 0xfc00) == 0xd800) {
      count--;
    }
    if (count == 0) throw const ApiFailure(400, 'invalid_anchor');
    return notes.add(book.id, {
      'id': const Uuid().v4(),
      'href': data['href'],
      'start': start,
      'end': start + count,
      'quote': passage!.substring(0, count),
      'body': body.trim(),
      'chapter': ?int.tryParse(chapter?.replaceAll(RegExp('[^0-9]'), '') ?? ''),
    });
  }
}

class RemoteControl {
  const RemoteControl(this.api);
  final Api api;
  Future<void> command(String id, String action) async {
    await ApiCalls(api).postDevicesIdCommands(
      id: id,
      body: RemoteCommandInput(action: action),
    );
  }

  Future<RemoteNow> now(String id) async =>
      RemoteNow(await api.get(Operation.getDevicesIdNow, path: {'id': id}));

  Future<List<RemoteNow>> live() async {
    if (api.isDisplay) return [];
    final result = <RemoteNow>[];
    for (final device in await Pairing(api).devices()) {
      try {
        final current = await now(device['id'] as String);
        if (current.live) result.add(current);
      } on ApiFailure catch (e) {
        if (e.signedOut) rethrow;
      }
    }
    return result;
  }
}
