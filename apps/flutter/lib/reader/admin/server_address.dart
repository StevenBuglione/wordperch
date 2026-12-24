import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/access.dart' show serverPlace;
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart';
import '../i18n/language.dart';
import '../intelligence/sign_in.dart' show openProvider;
import '../password_field.dart' show PhoneGlyphButton;
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import 'address_progress.dart';
import 'address_words.dart';
import 'agent_downloads.dart' show openTerms;
import 'agent_program_row.dart';
import 'common.dart';
import 'decision_sheet.dart';

const _terms = 'https://letsencrypt.org/repository/';

class SecureAddress extends StatefulWidget {
  const SecureAddress(this.api, {super.key});
  final Api api;

  static final _offers = Expando<bool>();
  static bool? known(Api api) => _offers[api];
  static Future<bool> offered(Api api) async {
    try {
      final found = await ApiCalls(api).serverAddress();
      return _offers[api] = found.available || found.ownAddress != null;
    } on ApiFailure catch (failure) {
      return failure.status == 404 ? _offers[api] = false : known(api) ?? false;
    } on Object {
      return known(api) ?? false;
    }
  }

  @override
  State<SecureAddress> createState() => _SecureAddressState();
}

class _SecureAddressState extends State<SecureAddress>
    with KeepsFresh<SecureAddress> {
  static const _soon = Duration(seconds: 2), _later = Duration(seconds: 15);

  late final _calls = ApiCalls(widget.api);
  Timer? _timer;
  ServerAddress? _found;
  AddressChoiceReach _choice = AddressChoiceReach.private;
  String? _failure;
  bool _busy = false, _away = false;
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

  bool _making(ServerAddress found) =>
      found.reach != null &&
      found.problem == null &&
      found.phase != ServerAddressPhase.ready;

  Future<void> _look() async {
    if (_busy) return;
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final found = await _calls.serverAddress();
      if (!mounted || turn != _turn) return;
      setState(() => _take(found));
    } on Object catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() => _missed(e));
    }
    _follow();
  }

  void _take(ServerAddress found) {
    _found = found;
    _failure = null;
    _away = false;
  }

  void _missed(Object failure) {
    final found = _found;
    _away =
        found != null &&
        _making(found) &&
        failure is ApiFailure &&
        failure.unavailable;
    _failure = _away ? null : humanError(failure);
  }

  void _follow() {
    _timer?.cancel();
    final found = _found;
    if (found == null || found.reach == null || _failure != null) return;
    if (_making(found)) {
      _timer = Timer(_soon, _look);
    } else if (found.problem != null) {
      _timer = Timer(_later, _look);
    }
  }

  Future<void> _turnTo(AddressChoiceReach? reach) async {
    if (_busy) return;
    _timer?.cancel();
    _turn++;
    setState(() => _busy = true);
    try {
      final found = await _calls.chooseServerAddress(
        body: AddressChoice(reach: reach),
      );
      if (mounted) setState(() => _take(found));
    } on Object catch (e) {
      if (mounted) toast(context, addressRefusal(context.words, e));
    }
    if (!mounted) return;
    setState(() => _busy = false);
    _follow();
  }

  Future<bool> _agreesTo(AddressChoiceReach reach) {
    final w = context.words;
    return switch (reach) {
      AddressChoiceReach.public => showDecision(context, w.addressFamilyTitle, [
        w.addressFamilyBody,
      ], w.addressFamilyConfirm),
      AddressChoiceReach.private => showDecision(context, w.addressMineTitle, [
        w.addressMineBody,
      ], w.addressMineConfirm),
    };
  }

  Future<void> _make() async {
    final reach = _choice;
    if (reach == AddressChoiceReach.public && !await _agreesTo(reach)) return;
    if (mounted) await _turnTo(reach);
  }

  Future<void> _change(AddressChoiceReach reach) async {
    if (await _agreesTo(reach) && mounted) await _turnTo(reach);
  }

  Future<void> _turnOff() async {
    final w = context.words;
    final agreed = await confirm(
      context,
      w.addressOffTitle,
      w.addressOffBody,
      w.addressOff,
      destructive: true,
    );
    if (agreed && mounted) await _turnTo(null);
  }

  Future<void> _copy(String address) async {
    await Clipboard.setData(ClipboardData(text: address));
    if (mounted) toast(context, context.words.setupCopied);
  }

  AddressChoiceReach? _current(ServerAddress found) => switch (found.reach) {
    ServerAddressReach.private => AddressChoiceReach.private,
    ServerAddressReach.public => AddressChoiceReach.public,
    null => null,
  };

  Widget _people(
    AddressChoiceReach? current,
    ValueChanged<AddressChoiceReach> choose, {
    String? footer,
  }) {
    final w = context.words;
    return PhoneGroup(
      [
        for (final (reach, title, note) in [
          (AddressChoiceReach.private, w.addressMine, w.addressMineNote),
          (AddressChoiceReach.public, w.addressFamily, w.addressFamilyNote),
        ])
          PhoneRow(
            title,
            subtitle: note,
            selected: reach == current,
            trailing: PhoneCheck(reach == current),
            disclosure: false,
            onTap: _busy || reach == current ? null : () => choose(reach),
          ),
      ],
      title: w.addressWho,
      footer: footer,
    );
  }

  Widget _action(String label, VoidCallback run) => PhoneRow(
    label,
    tint: _busy ? muted : Tones.of(context).accent,
    disclosure: false,
    onTap: _busy ? null : run,
  );

  Widget _offSwitch() => PhoneGroup([
    PhoneRow(
      context.words.addressOff,
      tint: _busy ? muted : destructiveTint(context),
      disclosure: false,
      onTap: _busy ? null : _turnOff,
    ),
  ]);

  Widget _address(String address, {String? footer, List<Widget>? more}) =>
      PhoneGroup(
        [
          PhoneRow(
            serverPlace(Uri.parse(address)),
            trailing: PhoneGlyphButton(
              context.words.addressCopy,
              Icons.content_copy,
              () => unawaited(_copy(address)),
            ),
          ),
          ...?more,
        ],
        title: context.words.addressYours,
        footer: footer,
      );

  List<Widget> _off() {
    final w = context.words;
    return [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 4, 18, 22),
        child: text(
          w.addressAbout,
          PhoneType.row,
          tracking: -.12,
          height: 1.35,
        ),
      ),
      _people(
        _choice,
        (reach) => setState(() => _choice = reach),
        footer: w.addressPublicNote,
      ),
      PhoneGroup([_action(w.addressTerms, () => openTerms(context, _terms))]),
      FilledButton(onPressed: _busy ? null : _make, child: Text(w.addressMake)),
    ];
  }

  List<Widget> _trouble(ServerAddress found, AddressProblem problem) {
    final w = context.words;
    return [
      PhoneGroup([
        PhoneRow(
          w.addressTrouble,
          tint: ProgramTones(context).bad,
          subtitle: addressFault(w, problem.code) ?? problem.cause,
        ),
        _action(
          asksForSignIn(problem) ? w.addressAgain : w.addressRetry,
          () => _turnTo(_current(found)),
        ),
      ]),
      if (found.origin case final origin?) _address(origin),
      _offSwitch(),
    ];
  }

  List<Widget> _ready(ServerAddress found) {
    final w = context.words;
    final until = dateAt(context, found.signedInUntil);
    final public = found.reach == ServerAddressReach.public;
    return [
      if (found.origin case final origin?)
        _address(
          origin,
          footer: public ? w.addressFamilyReady : w.addressMineReady,
          more: [
            _action(
              w.addressOpen,
              () => openProvider(context, Uri.parse(origin)),
            ),
          ],
        ),
      if (until != null)
        PhoneGroup([
          PhoneRow(w.addressSignedIn, value: w.addressUntil(until)),
          if (found.endsSoon)
            _action(w.addressAgain, () => _turnTo(_current(found))),
        ], footer: found.endsSoon ? w.addressAgainNote : null),
      _people(_current(found), _change),
      _offSwitch(),
    ];
  }

  List<Widget> _content() {
    final found = _found;
    if (_failure case final failure?) return [Notice(failure, retry: _look)];
    if (found == null) {
      return const [
        Center(
          child: Padding(
            padding: EdgeInsets.all(40),
            child: CircularProgressIndicator.adaptive(),
          ),
        ),
      ];
    }
    if (found.ownAddress case final own?) {
      return [_address(own, footer: context.words.addressOwn)];
    }
    if (!found.available) return [Notice(context.words.addressFaultNotOffered)];
    if (found.reach == null) return _off();
    if (found.problem case final problem?) return _trouble(found, problem);
    if (found.phase == ServerAddressPhase.ready) return _ready(found);
    return [
      AddressProgress(
        found,
        away: _away,
        stop: _busy || found.origin != null ? null : () => _turnTo(null),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: _content(),
  );
}
