import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'time_zone.dart';

export 'api/models.g.dart'
    show
        AdminHelpers,
        AdminHelpersReader,
        Helper,
        HelperBook,
        HelperBookCoverState,
        HelperCard,
        HelperChange,
        HelperDiary,
        HelperDiaryEntry,
        HelperEdit,
        HelperExample,
        HelperHistory,
        HelperOption,
        HelperPress,
        HelperPreview,
        HelperQuote,
        HelperRow,
        HelperRowState,
        HelperRun,
        HelperRunEnded,
        HelperRunUndo,
        HelperSentence,
        HelperState,
        HelperTurn,
        HelperTurnKind,
        HelperVersion,
        HelperWord,
        Helpers,
        HomeHelper,
        HomeHelpers;

class HelperDesk extends ChangeNotifier {
  HelperDesk(this.api, {this.changed, this.zone = deviceZone});
  final Api api;
  final VoidCallback? changed;
  final ZoneName zone;
  late final _calls = ApiCalls(api);

  String? _language;
  int? _wpm;
  (String?, int?, String)? _told;
  bool _gone = false;

  void speak(String language, int wpm) {
    _language = language;
    _wpm = wpm;
    final told = _told;
    if (told != null && told.$1 != language) unawaited(keepTime());
  }

  Future<String> _zone() async => await zone() ?? 'UTC';

  Future<Helpers> all() async {
    await keepTime();
    return _calls.readerHelpers(language: _language, wpm: _wpm);
  }

  Future<void> keepTime() async {
    final here = await zone();
    if (here == null || api.isDisplay) return;
    final now = (_language, _wpm, here);
    if (_told == now) return;
    try {
      await _calls.setHelperClock(
        language: _language,
        wpm: _wpm,
        body: HelperClock(zone: here),
      );
      _told = now;
    } on ApiFailure catch (_) {}
  }

  Future<HelperPreview> preview(
    String example,
    List<HelperChange> changes,
  ) async => _calls.previewHelper(
    language: _language,
    wpm: _wpm,
    body: HelperTry(example: example, changes: changes, zone: await _zone()),
  );

  Future<Helper> keep(
    HelperPreview preview,
    List<HelperChange> changes,
    String operation,
  ) async => _done(
    await _calls.keepHelper(
      language: _language,
      wpm: _wpm,
      body: HelperKeep(
        operationId: operation,
        example: preview.example,
        changes: changes,
        fingerprint: preview.fingerprint,
        zone: await _zone(),
      ),
    ),
  );

  Future<Helper> page(String id) =>
      _calls.readerHelper(id: id, language: _language, wpm: _wpm);

  Future<HelperHistory> history(String id) =>
      _calls.readerHelperHistory(id: id, language: _language, wpm: _wpm);

  Future<Helper> change(String id, HelperEdit edit) async => _done(
    await _calls.changeHelper(
      id: id,
      language: _language,
      wpm: _wpm,
      body: edit,
    ),
  );

  Future<Helper> press(String id, HelperPress press) async => _done(
    await _calls.pressHelper(
      id: id,
      language: _language,
      wpm: _wpm,
      body: HelperPressed(operationId: newOperation(), rule: press.rule),
    ),
  );

  Future<Helper> takeBack(String id, String run) async => _done(
    await _calls.undoHelperRun(
      id: id,
      run: run,
      language: _language,
      wpm: _wpm,
    ),
  );

  Future<void> remove(String id) async {
    await _calls.removeHelper(id: id);
    _tell();
  }

  Future<void> closeOffer() => _calls.closeHelperOffer();

  static String newOperation() => const Uuid().v4();

  Helper _done(Helper helper) {
    _tell();
    return helper;
  }

  void _tell() {
    if (_gone) return;
    notifyListeners();
    changed?.call();
  }

  void changedElsewhere() {
    if (!_gone) notifyListeners();
  }

  @override
  void dispose() {
    _gone = true;
    super.dispose();
  }
}
