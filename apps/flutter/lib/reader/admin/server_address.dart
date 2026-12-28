import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/access.dart' show serverPlace;
import '../../data/api/models.g.dart';
import '../../data/server_address.dart';
import '../../domain/address_lines.dart';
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
final _machines = Uri.https('login.tailscale.com', '/admin/machines');

class SecureAddress extends StatefulWidget {
  const SecureAddress(this.api, {super.key});
  final Api api;

  static bool? known(Api api) => ServerAddressWatch.known(api);
  static Future<bool> offered(Api api) => ServerAddressWatch.offered(api);

  @override
  State<SecureAddress> createState() => _SecureAddressState();
}

class _SecureAddressState extends State<SecureAddress>
    with KeepsFresh<SecureAddress> {
  late final _watch = ServerAddressWatch(widget.api);
  AddressChoiceReach _choice = AddressChoiceReach.private;
  bool _signedOut = false;
  bool get _busy => _watch.busy;

  @override
  void initState() {
    super.initState();
    unawaited(_watch.look());
  }

  @override
  void dispose() {
    _watch.dispose();
    super.dispose();
  }

  @override
  Future<void> look() => _watch.look();

  Future<void> _turnTo(AddressChoiceReach? reach) => _tell(() async {
    final listed = switch (_watch.address) {
      final found? => staysListed(found),
      null => false,
    };
    await _watch.turnTo(reach);
    if (mounted) setState(() => _signedOut = reach == null && listed);
  });

  Future<void> _tell(Future<void> Function() change) async {
    try {
      await change();
    } on Object catch (e) {
      if (mounted) toast(context, addressRefusal(context.words, e));
    }
  }

  Future<bool> _agreesTo(AddressChoiceReach reach) => switch (reach) {
    AddressChoiceReach.public => showDecision(
      context,
      (w) => w.addressFamilyTitle,
      (w) => [w.addressFamilyBody],
      (w) => w.addressFamilyConfirm,
    ),
    AddressChoiceReach.private => showDecision(
      context,
      (w) => w.addressMineTitle,
      (w) => [w.addressMineBody],
      (w) => w.addressMineConfirm,
    ),
  };

  Future<void> _make() async {
    final reach = _choice;
    if (reach == AddressChoiceReach.public && !await _agreesTo(reach)) return;
    if (mounted) await _turnTo(reach);
  }

  Future<void> _change(AddressChoiceReach reach) async {
    if (await _agreesTo(reach) && mounted) await _turnTo(reach);
  }

  Future<void> _turnOff() async {
    final agreed = await confirm(
      context,
      (w) => w.addressOffTitle,
      (w) => w.addressOffBody,
      (w) => w.addressOff,
      destructive: true,
    );
    if (agreed && mounted) await _turnTo(null);
  }

  Future<void> _copy(String address) async {
    await Clipboard.setData(ClipboardData(text: address));
    if (mounted) toast(context, context.words.setupCopied);
  }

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
            breakable(serverPlace(Uri.parse(address))),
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
      if (_signedOut)
        PhoneGroup([
          _action(
            w.addressLeftOpen,
            () => unawaited(openProvider(context, _machines)),
          ),
        ], footer: w.addressLeft),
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

  List<Widget> _trouble(ServerAddress found, ServerFault problem) {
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
          () => _tell(_watch.tryAgain),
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
            _action(w.addressAgain, () => _tell(_watch.tryAgain)),
        ], footer: found.endsSoon ? w.addressAgainNote : null),
      _people(_watch.reach, _change),
      _offSwitch(),
    ];
  }

  List<Widget> _content() {
    final found = _watch.address;
    if (_watch.failure case final failure?) {
      return [Notice(humanError(failure), retry: _watch.look)];
    }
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
        away: _watch.away,
        stop: _busy || found.origin != null ? null : () => _turnTo(null),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _watch,
    builder: (_, _) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: _content(),
    ),
  );
}
