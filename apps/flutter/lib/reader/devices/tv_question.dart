import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../lock/scope.dart';
import '../phone_sign_in.dart';
import '../settings/form_sheet.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';

Future<bool?> askToConnect(BuildContext context, String tv) => showPhoneForm(
  context,
  _Connect(tv, asks: AppLockScope.of(context)?.on ?? false),
);

class _TvSign extends StatelessWidget {
  const _TvSign(this.title, this.body);
  final String title, body;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      WpGlyph(Icons.tv, size: 46, color: Tones.of(context).ink),
      gap(14),
      Semantics(
        header: true,
        child: text(
          title,
          26,
          bold: true,
          align: TextAlign.center,
          phone: PhoneText.heading,
        ),
      ),
      gap(8),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12),
        child: text(
          body,
          PhoneType.row,
          height: 1.3,
          color: muted,
          align: TextAlign.center,
        ),
      ),
      gap(22),
    ],
  );
}

class _Connect extends StatefulWidget {
  const _Connect(this.tv, {required this.asks});
  final String tv;
  final bool asks;

  @override
  State<_Connect> createState() => _ConnectState();
}

class _ConnectState extends State<_Connect> {
  late bool asks = widget.asks;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(16, 26, 16, 8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _TvSign(w.devicesConnectNamed(widget.tv), w.tvConnectShows),
          PhoneGroup(
            [
              SettingsSwitch(
                w.tvAskFirst,
                asks,
                (on) => setState(() => asks = on),
              ),
            ],
            elevated: true,
            footer: asks ? w.tvAskFirstOn : w.tvAskFirstOff,
          ),
          PhoneSignInButton(
            busy: false,
            submit: () => Navigator.pop(context, asks),
            label: w.devicesConnect,
          ),
          gap(12),
          PhoneGroup([
            SettingsItem(
              w.commonCancel,
              action: SettingAction.perform,
              onTap: () => Navigator.pop(context),
            ),
          ], elevated: true),
        ],
      ),
    );
  }
}

class AskFirstRow extends StatefulWidget {
  const AskFirstRow(this.session, this.tv, {super.key});
  final LibrarySession session;
  final String tv;

  @override
  State<AskFirstRow> createState() => _AskFirstRowState();
}

class _AskFirstRowState extends State<AskFirstRow> {
  bool? _wish;

  Future<void> _set(bool on) async {
    setState(() => _wish = on);
    try {
      await RemoteControl(widget.session.api).askFirst(widget.tv, on: on);
      widget.session.tvs.look();
    } on Object catch (e) {
      if (!mounted) return;
      setState(() => _wish = null);
      toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.session.tvs,
    builder: (context, _) {
      final now = widget.session.tvs.named(widget.tv);
      return SettingsSwitch(
        context.words.tvAskFirst,
        _wish ?? now?.askFirst ?? false,
        now == null ? null : (on) => unawaited(_set(on)),
      );
    },
  );
}

class TvTurns {
  TvTurns(this.session, this._navigator) {
    session.tvs.addListener(_heard);
  }
  final LibrarySession session;
  final NavigatorState? Function() _navigator;
  String? _asking;
  bool _answered = false;

  void _heard() {
    final asks = session.tvs.all.where((tv) => tv.asks).firstOrNull;
    if (_asking == null) {
      if (asks != null) unawaited(_ask(asks));
    } else if (asks?.id != _asking && !_answered) {
      _answered = true;
      _navigator()?.popUntil((r) => r.settings.name != TvTurnPage.route);
    }
  }

  Future<void> _ask(RemoteNow tv) async {
    _asking = tv.id;
    _answered = false;
    try {
      final here = _navigator()?.context;
      if (here == null) return;
      await AppLockScope.of(here)?.whenOpen();
      final navigator = _navigator();
      if (navigator == null || _answered) return;
      Haptics.open();
      await navigator.push<void>(
        MaterialPageRoute(
          fullscreenDialog: true,
          settings: const RouteSettings(name: TvTurnPage.route),
          builder: (_) => TvTurnPage(session, tv, done: () => _answered = true),
        ),
      );
    } finally {
      _asking = null;
    }
  }

  void dispose() {
    session.tvs.removeListener(_heard);
  }
}

class TvTurnPage extends StatefulWidget {
  const TvTurnPage(this.session, this.tv, {required this.done, super.key});
  static const route = 'tv-turn';
  final LibrarySession session;
  final RemoteNow tv;
  final VoidCallback done;

  @override
  State<TvTurnPage> createState() => _TvTurnPageState();
}

class _TvTurnPageState extends State<TvTurnPage> {
  bool _busy = false;
  String? _problem;

  Future<void> _answer({required bool yes}) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _problem = null;
    });
    try {
      await RemoteControl(widget.session.api).answer(widget.tv.id, yes: yes);
      if (!mounted) return;
      if (yes) Haptics.success();
      widget.done();
      Navigator.pop(context);
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _problem = humanError(e);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) unawaited(_answer(yes: false));
      },
      child: Scaffold(
        backgroundColor: tones.canvas,
        body: SafeArea(
          minimum: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(
                child: Center(
                  child: SingleChildScrollView(
                    child: _TvSign(
                      w.tvTurnAsk(widget.session.reader.name, widget.tv.name),
                      w.tvTurnBody,
                    ),
                  ),
                ),
              ),
              if (_problem case final problem?)
                Semantics(
                  liveRegion: true,
                  child: Padding(
                    padding: const EdgeInsets.only(bottom: 14),
                    child: text(
                      problem,
                      15,
                      color: tones.notice,
                      align: TextAlign.center,
                    ),
                  ),
                ),
              PhoneSignInButton(
                busy: _busy,
                submit: () => unawaited(_answer(yes: true)),
                label: w.tvTurnYes,
              ),
              gap(6),
              TextButton(
                style: TextButton.styleFrom(minimumSize: const Size(44, 52)),
                onPressed: _busy ? null : () => unawaited(_answer(yes: false)),
                child: text(w.tvTurnNo, 17, weight: FontWeight.w600),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
