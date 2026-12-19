import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/personal.dart';

typedef Summary = ({String label, int slot, String? preferred});

Summary summarize(List<DeviceAccount> slots) {
  for (final (i, s) in slots.indexed) {
    if (s.notice == 'CHECK_CHATGPT') {
      return (
        label: s.state == 'EXPIRED' ? 'Finish sign-out' : 'Review access',
        slot: i,
        preferred: null,
      );
    }
    if (s.notice == 'CHECK_KEYS' || s.notice == 'LOCAL_ONLY') {
      return (label: 'Review keys', slot: i, preferred: null);
    }
  }
  for (final state in ['EXPIRED', 'UNKNOWN']) {
    final i = slots.indexWhere((s) => s.state == state);
    if (i != -1) {
      return (
        label: state == 'EXPIRED' ? 'Session expired' : 'Check connection',
        slot: i,
        preferred: null,
      );
    }
  }
  final active = slots.indexed.where((e) => e.$2.connected);
  if (active.isEmpty) return (label: 'Sign in', slot: 0, preferred: null);
  if (active.length > 1) {
    return (
      label: '${active.length} connected',
      slot: active.first.$1,
      preferred: null,
    );
  }
  final (i, value) = active.single;
  return (
    slot: i,
    preferred: value.preferred,
    label: switch (value.state) {
      'KEY' => 'Key saved',
      'PLAN' => 'Plan connected',
      _ => 'Identity only',
    },
  );
}

class DeviceController extends ChangeNotifier {
  DeviceController(this.accounts, this.reader, this.provider, this.slot);
  final PersonalAccounts accounts;
  final String reader;
  final PersonalProvider provider;
  bool get chat => provider == PersonalProvider.chatgpt;
  int slot;
  DeviceAccount? value;
  PersonalAction? busy;
  bool _closed = false, cancelling = false, cancelFailed = false;
  int _run = 0;
  Future<List<DeviceAccount>> slots() async => [
    for (int i = 0; i < provider.slots; i++)
      if (!_closed)
        await accounts.command(
          reader,
          provider,
          PersonalAction.status,
          slot: i,
        ),
  ];
  void chooseSlot(int i) {
    if (_closed || busy != null || i < 0 || i >= provider.slots) return;
    slot = i;
    value = null;
    unawaited(run(PersonalAction.status));
  }

  void hide() {
    final s = value;
    if (s == null || busy != null) return;
    value = DeviceAccount(s.state, preferred: s.preferred);
    notifyListeners();
  }

  Future<void> run(PersonalAction action, {String? choice}) async {
    if (_closed || busy != null) return;
    if (action == PersonalAction.cancel) {
      return;
    }
    if (action.model && value?.state != 'PLAN') return;
    if (action == PersonalAction.preferModel &&
        value?.models?.any((m) => m.choice == choice) != true) {
      return;
    }
    _run++;
    busy = action;
    notifyListeners();
    final result = await accounts.command(
      reader,
      provider,
      action,
      slot: slot,
      choice: choice,
    );
    if (_closed) return;
    value = result;
    busy = null;
    cancelling = cancelFailed = false;
    notifyListeners();
  }

  Future<void> cancel() async {
    if (busy != PersonalAction.connect || cancelling || _closed) return;
    final token = _run;
    cancelling = true;
    cancelFailed = false;
    notifyListeners();
    final result = await accounts.command(
      reader,
      provider,
      PersonalAction.cancel,
      slot: slot,
    );
    if (_closed || _run != token || busy != PersonalAction.connect) return;
    if (result.notice != 'CANCELLED') {
      cancelling = false;
      cancelFailed = true;
      notifyListeners();
    }
  }

  @override
  void dispose() {
    _closed = true;
    if (busy == PersonalAction.connect && !cancelling) {
      unawaited(
        accounts.command(reader, provider, PersonalAction.cancel, slot: slot),
      );
    }
    super.dispose();
  }
}
