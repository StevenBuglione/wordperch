import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../ask_controller.dart';
import '../guest/guest.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'opening.dart';
import 'rows.dart';

enum PhoneHelp { away, near, ready, hearing }

class PhoneInput extends ChangeNotifier implements GuestSeat {
  PhoneInput(
    LibrarySession session,
    this.chat, {
    required this.shown,
    required this.listens,
  }) : guest = session.tv?.guest {
    chat.addListener(_changed);
    guest
      ?..addListener(_changed)
      ..taken.addListener(_took);
    unawaited(_wonder(session));
  }

  static const _settles = Duration(milliseconds: 500);
  static const _looks = Duration(seconds: 8);
  static const _late = Duration(seconds: 3);
  static const _tries = 40;

  final AskController chat;
  final TvGuest? guest;
  final VoidCallback shown, listens;

  CatalogBook? _about;
  Timer? _soon, _look, _again;
  String? _offer, _offered, _thread;
  bool _known = false, _near = false, _taken = false;
  bool _seated = false, _engaged = false, _closed = false;
  int _tried = 0;

  String? get _open => chat.thread?['id'] as String?;

  PhoneHelp get help => switch (guest) {
    null => PhoneHelp.away,
    TvGuest(hears: true) when _seated => PhoneHelp.hearing,
    _ when !_near => PhoneHelp.away,
    _ when _taken => PhoneHelp.ready,
    _ when _offer != null => PhoneHelp.near,
    _ => PhoneHelp.away,
  };

  Future<void> _wonder(LibrarySession session) async {
    try {
      _about = (await session.home).askBook;
    } on Object catch (_) {}
    _known = true;
    _changed();
  }

  void place({required bool seated}) {
    if (_closed || seated == _seated) return;
    _seated = seated;
    seated ? guest?.seat(this) : guest?.unseat(this);
  }

  void engage({required bool on}) {
    if (_closed || on == _engaged) return;
    _engaged = on;
    _look?.cancel();
    if (on) {
      _look = Timer.periodic(_looks, (_) => unawaited(_seek()));
      unawaited(_seek());
    }
    _changed();
  }

  Future<void> _seek() async {
    final guest = this.guest;
    if (guest == null || !guest.canHandOver) return;
    final near = await guest.phoneNear();
    if (_closed) return;
    final lapsed = !_taken && guest.handoff?.id != _offer;
    if (_taken && !near || lapsed) {
      _offered = _offer = null;
      _taken = false;
    }
    if (near != _near) {
      _near = near;
      notifyListeners();
    }
    _changed();
  }

  void _changed() {
    if (_closed) return;
    notifyListeners();
    _soon ??= Timer(_settles, () {
      _soon = null;
      _settle();
    });
    _await();
  }

  void _settle() {
    final guest = this.guest;
    if (_closed || guest == null) return;
    if (!_engaged) {
      if (_taken) return;
      if (_offer case final old?) guest.withdraw(old);
      _offered = _offer = null;
      return;
    }
    if (!_known || !guest.canHandOver || !chat.canAsk) return;
    if (chat.busy || chat.responding) return;
    final book = chat.book ?? (_open == null ? _about : null);
    final about = chat.thread?['book'] as String? ?? book?.id;
    final key = '$_open/$about';
    if (key == _offered) return;
    _offered = key;
    _taken = false;
    _offer = guest.handOver(
      HandKind.chat,
      target: _open,
      book: about,
      title: chat.thread?['title'] as String? ?? book?.title,
    );
    notifyListeners();
  }

  void _took() {
    if (_offer == null || guest?.taken.value != _offer) return;
    _taken = _near = true;
    notifyListeners();
  }

  @override
  void show(String thread) {
    _thread = thread;
    _tried = 0;
    _taken = _near = true;
    unawaited(_read(thread));
  }

  Future<void> _read(String thread) async {
    await chat.load(thread, update: thread == _open);
    if (_closed || _open != thread) return;
    _offered = '$thread/${chat.thread?['book']}';
    shown();
    _await();
  }

  void _await() {
    final thread = _thread;
    if (thread == null || !_seated || chat.busy) return;
    final loaded = _open == thread;
    final answered = chat.messages.lastOrNull?['role'] != 'reader';
    if (loaded && (answered || chat.responding) || _tried >= _tries) {
      _again?.cancel();
      _again = null;
      return;
    }
    _again ??= Timer(_late, () {
      _again = null;
      _tried++;
      if (!_closed && _thread == thread) unawaited(_read(thread));
    });
  }

  @override
  void hear({required bool on}) {
    if (on) _taken = _near = true;
    notifyListeners();
    if (on) listens();
  }

  @override
  void dispose() {
    _closed = true;
    _soon?.cancel();
    _look?.cancel();
    _again?.cancel();
    chat.removeListener(_changed);
    final guest = this.guest, offer = _offer;
    guest
      ?..removeListener(_changed)
      ..taken.removeListener(_took);
    if (guest != null) {
      scheduleMicrotask(() {
        guest.unseat(this);
        if (offer != null) guest.withdraw(offer);
      });
    }
    super.dispose();
  }
}

class PhoneLine extends StatelessWidget {
  const PhoneLine(this.help, {super.key});
  final PhoneHelp help;

  @override
  Widget build(BuildContext context) {
    final words = context.words, tones = Tones.of(context);
    final (title, how) = switch (help) {
      PhoneHelp.hearing => (words.tvGuestListening, words.tvGuestSay),
      PhoneHelp.ready => (words.couchPhoneReady, words.couchPhoneReadyHow),
      _ => (words.couchPhoneNear, words.couchPhoneNearHow),
    };
    return Semantics(
      liveRegion: true,
      child: Row(
        spacing: 28,
        children: [
          WpGlyph(
            help == PhoneHelp.hearing
                ? Icons.mic_none_rounded
                : Icons.phone_iphone,
            size: 60,
            color: tones.ink,
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 6,
              children: [
                text(title, CouchText.name, bold: true, lines: 2),
                text(how, CouchText.small, color: muted, height: 1.4),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
