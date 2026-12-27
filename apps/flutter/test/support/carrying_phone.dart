import 'dart:typed_data';

import 'package:wordperch_playground/data/offline/sound_carrier.dart';

import 'audiobook.dart';
import 'kept_sound.dart';

class CarriedSounds extends MemorySounds {
  late CarryingPhone phone;
  @override
  Future<void> remove(String recording, [String? name]) async {
    if (name == null) await phone.stop(recording);
    await super.remove(recording, name);
  }
}

class CarryingPhone implements SoundCarrier {
  CarryingPhone(this.server, this.sounds) {
    sounds.phone = this;
  }
  final AudiobookServer server;
  final CarriedSounds sounds;
  final open = <SoundOrder>[];
  final ordered = <SoundOrder>[];
  final cookies = <String?>[];
  final waits = <String>{};
  var _answers = <SoundAnswer>[];
  final _heard = <void Function()>{};
  String? owner;
  int looks = 0;

  @override
  Future<void> order(
    String owner,
    String? cookie,
    List<SoundOrder> files,
  ) async {
    this.owner = owner;
    cookies.add(cookie);
    ordered.addAll(files);
    for (final file in files) {
      open
        ..removeWhere(
          (one) => one.recording == file.recording && one.part == file.part,
        )
        ..add(file);
    }
  }

  @override
  Future<SoundsSeen> look(String owner) async {
    looks++;
    final answers = _answers;
    _answers = [];
    return (
      answers: answers,
      have: {
        for (final one in open)
          one.recording: sounds.kept.entries
              .where((kept) => RegExp(r'/\d+$').hasMatch(kept.key))
              .fold<int>(0, (sum, kept) => sum + kept.value.length),
      },
      waits: {...waits},
    );
  }

  @override
  Future<void> stop([String? recording]) async {
    bool gone(String id) => recording == null || id == recording;
    open.removeWhere((one) => gone(one.recording));
    _answers.removeWhere((one) => gone(one.recording));
  }

  @override
  void Function() listen(void Function() changed) {
    _heard.add(changed);
    return () => _heard.remove(changed);
  }

  void tell() {
    for (final heard in [..._heard]) {
      heard();
    }
  }

  void bring(int part, {bool quietly = false}) {
    final file = open.firstWhere((one) => one.part == part);
    open.remove(file);
    sounds.kept['${file.recording}/$part'] = Uint8List.fromList(
      server.sound(part),
    );
    _answers.add((
      recording: file.recording,
      part: part,
      status: 200,
      code: null,
      tag: server.tag,
      stored: true,
    ));
    if (!quietly) tell();
  }

  void refuse(int status, String? code) {
    for (final file in open) {
      _answers.add((
        recording: file.recording,
        part: file.part,
        status: status,
        code: code,
        tag: null,
        stored: false,
      ));
    }
    open.clear();
    tell();
  }
}
