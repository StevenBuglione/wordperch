import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/ai_accounts.dart';
import '../../data/api.dart' show ApiFailure;

enum ConnectionStep {
  confirm,
  terms,
  starting,
  device,
  paste,
  key,
  qr,
  question,
  connected,
  expired,
  refused,
  cancelled,
  failed,
}

class SignInController extends ChangeNotifier {
  SignInController(
    this.accounts,
    this.account,
    this.surface, {
    required this.qrOnly,
    String? reference,
  }) : _reference = reference {
    if (reference != null) {
      step = ConnectionStep.confirm;
    } else {
      unawaited(start());
    }
  }
  final AiAccounts accounts;
  AiAccount account;
  final String surface;
  final bool qrOnly;
  String? _reference;
  String _shown = '';
  SignInOffer? offer;
  Uri? qr;
  Timer? _timer;
  ConnectionStep step = ConnectionStep.starting;
  bool saving = false, invalid = false, _closed = false;
  String? problem;
  int _generation = 0;
  int get _now => DateTime.now().millisecondsSinceEpoch ~/ 1000;
  void _show(ConnectionStep next) {
    if (_closed) return;
    _timer?.cancel();
    step = next;
    notifyListeners();
  }

  bool get linked =>
      step == ConnectionStep.connected || step == ConnectionStep.question;

  void finish() => _show(ConnectionStep.connected);

  Future<void> _connected() async {
    if (!qrOnly && !accounts.api.isDisplay) {
      try {
        final now = await accounts.read(account.id);
        if (now != null) account = now;
      } on Object catch (_) {}
    }
    _show(
      account.asks && step != ConnectionStep.qr
          ? ConnectionStep.question
          : ConnectionStep.connected,
    );
  }

  bool get mustAgree => account.disclosure?.agreed == false;

  Future<void> agree() async {
    final shown = account.disclosure;
    if (_closed || saving || shown == null || step != ConnectionStep.terms) {
      return;
    }
    saving = true;
    problem = null;
    notifyListeners();
    try {
      await accounts.agree(account, shown);
      final now = await accounts.read(account.id);
      if (now != null) account = now;
    } on Object catch (e) {
      _explain(e);
      problem ??= 'unreachable';
      try {
        final now = await accounts.read(account.id);
        if (now != null) account = now;
      } on Object catch (_) {}
    } finally {
      saving = false;
    }
    if (_closed) return;
    if (problem != null || mustAgree) {
      notifyListeners();
    } else if (account.state == 'connected') {
      await _connected();
    } else {
      await start();
    }
  }

  void _explain(Object error) => problem = error is! ApiFailure
      ? null
      : error.status == 0
      ? 'unreachable'
      : error.code;

  Future<void> _cancel(SignInOffer? previous) async {
    if (previous == null) return;
    try {
      await accounts.cancel(account, previous.flow);
    } on Object catch (_) {}
  }

  Future<void> start({bool scan = false}) async {
    if (_closed || saving) return;
    final version = ++_generation;
    final old = offer;
    offer = null;
    qr = null;
    invalid = false;
    problem = null;
    _show(ConnectionStep.starting);
    await _cancel(old);
    if (_closed || version != _generation) return;
    try {
      if (qrOnly || scan || accounts.api.isDisplay) {
        final handoff = await accounts.handoff(account, surface);
        if (_closed || version != _generation) return;
        qr = handoff.url;
        _shown = handoff.reference;
        _show(ConnectionStep.qr);
        _poll(version, handoff.expires);
      } else if (mustAgree) {
        _show(ConnectionStep.terms);
      } else if (account.key) {
        _show(ConnectionStep.key);
      } else {
        final reference = _reference;
        _reference = null;
        final signIn = await accounts.begin(
          account,
          surface,
          reference: reference,
        );
        if (_closed || version != _generation) {
          await _cancel(signIn);
          return;
        }
        if (!signIn.validPage || signIn.expires <= _now) {
          await _cancel(signIn);
          if (version == _generation) {
            _show(
              signIn.validPage ? ConnectionStep.expired : ConnectionStep.failed,
            );
          }
          return;
        }
        offer = signIn;
        _show(
          signIn.code == null ? ConnectionStep.paste : ConnectionStep.device,
        );
        _poll(version, signIn.expires);
      }
    } on Object catch (e) {
      if (version == _generation) {
        _explain(e);
        _show(ConnectionStep.failed);
      }
    }
  }

  void _poll(int version, int expires) {
    _timer = Timer(const Duration(seconds: 3), () async {
      if (_closed || version != _generation) return;
      if (_now >= expires) {
        offer = null;
        qr = null;
        _show(ConnectionStep.expired);
        return;
      }
      if (saving || step == ConnectionStep.paste) {
        _poll(version, expires);
        return;
      }
      String? state;
      try {
        state = step == ConnectionStep.qr
            ? await accounts.handed(account, _shown)
            : await accounts.progress(account, offer!.flow);
      } on Object catch (_) {}
      if (_closed || version != _generation) return;
      final next = switch (state) {
        'connected' => ConnectionStep.connected,
        'refused' => ConnectionStep.refused,
        'cancelled' => ConnectionStep.cancelled,
        'expired' => ConnectionStep.expired,
        _ => null,
      };
      if (next != null) {
        offer = null;
        if (next == ConnectionStep.connected) {
          await _connected();
        } else {
          _show(next);
        }
        qr = null;
      } else {
        _poll(version, expires);
      }
    });
  }

  Future<void> submit(String value) async {
    if (_closed ||
        saving ||
        qrOnly ||
        accounts.api.isDisplay ||
        value.isEmpty ||
        !(step == ConnectionStep.key || step == ConnectionStep.paste)) {
      return;
    }
    saving = true;
    invalid = false;
    problem = null;
    notifyListeners();
    final version = ++_generation;
    _timer?.cancel();
    SignInOffer? pending = offer;
    try {
      pending ??= await accounts.begin(account, surface, reference: _reference);
      _reference = null;
      if (_closed || version != _generation || pending.expires <= _now) {
        await _cancel(pending);
        if (!_closed) _show(ConnectionStep.expired);
        return;
      }
      offer = pending;
      final state = await accounts.complete(
        account,
        pending.flow,
        surface,
        value,
      );
      offer = null;
      if (state == 'connected') {
        await _connected();
      } else {
        _show(ConnectionStep.refused);
      }
    } on Object catch (e) {
      offer = null;
      await _cancel(pending);
      if (!_closed) {
        _explain(e);
        invalid = true;
        if (!account.key) _show(ConnectionStep.failed);
      }
    } finally {
      saving = false;
      if (!_closed) notifyListeners();
    }
  }

  @override
  void dispose() {
    if (_closed) return;
    _closed = true;
    _generation++;
    _timer?.cancel();
    if (!saving) unawaited(_cancel(offer));
    offer = null;
    qr = null;
    _reference = null;
    super.dispose();
  }
}
