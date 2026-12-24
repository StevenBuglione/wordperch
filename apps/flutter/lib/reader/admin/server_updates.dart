import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_updates.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import 'agent_downloads.dart' show openTerms;
import 'agent_program_row.dart';
import 'common.dart';
import 'decision_sheet.dart';
import 'place.dart';
import 'update_progress.dart';
import 'update_words.dart';

class ServerUpdates extends StatefulWidget {
  const ServerUpdates(this.api, this.open, {super.key});
  final Api api;
  final ValueChanged<OwnerPlace> open;

  @override
  State<ServerUpdates> createState() => _ServerUpdatesState();
}

class _ServerUpdatesState extends State<ServerUpdates>
    with KeepsFresh<ServerUpdates> {
  static const _soon = Duration(seconds: 2);

  final _absence = Absence();
  Timer? _timer;
  ServerUpdate? _update;
  String? _failure;
  bool _busy = false;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Future<void> look() => _look();

  Future<void> _look() async {
    if (_busy) return;
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final data = await widget.api.get(Operation.serverUpdate);
      if (!mounted || turn != _turn) return;
      setState(() => _take(data));
    } on Object catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() => _missed(e));
      _askAgain(e);
    }
    _follow();
  }

  void _take(Json data) {
    _update = ServerUpdate.from(data);
    _failure = null;
    _absence.ended();
  }

  void _missed(Object failure) {
    final changing = _update?.changing ?? false;
    if (changing && failure is ApiFailure && failure.unavailable) {
      _absence.missed(DateTime.now());
    } else {
      _failure = humanError(failure);
    }
  }

  void _askAgain(Object failure) {
    if (failure is ApiFailure && failure.code == 'owner_required') {
      const OwnerExpired().dispatch(context);
    }
  }

  void _follow() {
    _timer?.cancel();
    if (_failure == null && (_update?.changing ?? false)) {
      _timer = Timer(_soon, _look);
    }
  }

  Future<void> _send(Operation operation, Json body) async {
    if (_busy) return;
    _timer?.cancel();
    _turn++;
    setState(() => _busy = true);
    try {
      final data = await widget.api.get(operation, body: body);
      if (mounted) setState(() => _take(data));
    } on Object catch (e) {
      if (mounted) {
        toast(context, updateRefusal(context.words, e));
        _askAgain(e);
      }
    }
    if (!mounted) return;
    setState(() => _busy = false);
    _follow();
  }

  Future<void> _start(String version) async {
    final w = context.words;
    final agreed = await showDecision(context, w.updatesAsk(version), [
      w.updatesAskAway,
      w.updatesAskSafe,
    ], w.updatesConfirm);
    if (agreed && mounted) {
      await _send(Operation.startServerUpdate, {'version': version});
    }
  }

  Future<void> _goBack(EarlierVersion back) async {
    final w = context.words;
    final agreed = await showDecision(context, w.updatesBackAsk(back.version), [
      if (back.keepsWriting)
        w.updatesBackKeeps
      else ...[
        w.updatesBackLoses,
        w.updatesBackFile,
        w.updatesBackStays,
      ],
    ], w.updatesBackConfirm);
    if (agreed && mounted) {
      await _send(Operation.goBackServer, {'version': back.version});
    }
  }

  Widget _heading(String title, String? note, {IconData? glyph}) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 18, 20, 28),
    child: Column(
      children: [
        if (glyph != null) ...[
          ExcludeSemantics(
            child: WpGlyph(glyph, size: 46, color: ProgramTones(context).good),
          ),
          gap(14),
        ],
        Semantics(
          header: true,
          child: text(
            title,
            23,
            bold: true,
            align: TextAlign.center,
            phone: PhoneText.heading,
          ),
        ),
        if (note != null) ...[
          gap(6),
          text(
            note,
            PhoneType.row,
            color: muted,
            tracking: -.12,
            height: 1.35,
            align: TextAlign.center,
          ),
        ],
      ],
    ),
  );

  Widget _action(String label, VoidCallback run) => PhoneRow(
    label,
    tint: _busy ? muted : Tones.of(context).accent,
    disclosure: false,
    onTap: _busy ? null : run,
  );

  Widget? _news(ServerUpdate update, String title) {
    final notes = update.notes;
    if (update.whatsNew.isEmpty) return null;
    return PhoneGroup([
      for (final line in update.whatsNew) PhoneRow(line, roomy: true),
      if (notes != null)
        _action(context.words.updatesMore, () => openTerms(context, notes)),
    ], title: title);
  }

  List<Widget> _trouble(ServerUpdate update, ServerChange change) {
    final w = context.words;
    final back = update.back;
    return [
      PhoneGroup(
        [
          PhoneRow(
            troubleTitle(w, change),
            tint: ProgramTones(context).bad,
            subtitle: troubleNote(w, change, update.current),
            roomy: true,
          ),
          if (!change.goingBack)
            _action(w.updatesAgain, () => _start(change.version))
          else if (back != null)
            _action(w.updatesAgain, () => _goBack(back)),
        ],
        footer: change.goingBack || change.state != ChangeState.wentBack
            ? null
            : w.updatesFailedNote,
      ),
    ];
  }

  List<Widget> _newer(ServerUpdate update, String latest) {
    final w = context.words;
    return [
      _heading(
        w.updatesVersion(latest),
        update.managed && update.automatic == true
            ? w.updatesTonight
            : w.updatesHave(update.current),
      ),
      ?_news(update, w.updatesNews),
      if (!update.managed)
        PhoneGroup([
          PhoneRow(w.updateHow, onTap: () => widget.open(OwnerPlace.settings)),
        ], footer: '${w.updateWho} ${w.updateBackupFirst}')
      else ...[
        FilledButton(
          onPressed: _busy ? null : () => _start(latest),
          child: Text(w.updatesNow),
        ),
        gap(28),
      ],
    ];
  }

  List<Widget> _upToDate(ServerUpdate update) {
    final w = context.words;
    final checked = dateAt(context, update.checkedAt);
    return [
      if (!update.checks)
        _heading(w.updatesVersion(update.current), w.updateOffNote)
      else if (checked == null)
        _heading(w.updatesVersion(update.current), w.updatesUnchecked)
      else
        _heading(
          w.updatesFine,
          '${w.updatesVersion(update.current)}\n${w.updatesCheckedAt(checked)}',
          glyph: Icons.check_circle_outline,
        ),
      ?_news(update, w.updatesNewsHere),
    ];
  }

  Widget _automatic(bool on) {
    final w = context.words;
    return PhoneGroup([
      PhoneToggle(
        w.updatesAutomatic,
        on,
        _busy
            ? null
            : (on) => _send(Operation.chooseAutomaticUpdates, {'on': on}),
      ),
    ], footer: w.updatesAutomaticNote);
  }

  Widget _earlier(EarlierVersion back) {
    final w = context.words;
    final since = dateAt(context, back.since);
    return PhoneGroup([
      _action(w.updatesBack(back.version), () => _goBack(back)),
    ], footer: since == null ? null : w.updatesBackSince(since));
  }

  List<Widget> _content() {
    if (_failure case final failure?) return [Notice(failure, retry: _look)];
    final update = _update;
    if (update == null) {
      return const [
        Center(
          child: Padding(
            padding: EdgeInsets.all(40),
            child: CircularProgressIndicator.adaptive(),
          ),
        ),
      ];
    }
    if (update.change case final change? when update.changing) {
      return [
        UpdateProgress(
          change,
          away: _absence.away,
          late: _absence.tooLong(DateTime.now()),
        ),
      ];
    }
    final trouble = update.managed ? update.trouble : null;
    final latest = update.latest;
    return [
      if (trouble != null)
        ..._trouble(update, trouble)
      else if (latest != null)
        ..._newer(update, latest)
      else
        ..._upToDate(update),
      if (update.automatic case final on? when update.managed) _automatic(on),
      if (update.back case final back? when trouble == null) _earlier(back),
    ];
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: _content(),
  );
}
