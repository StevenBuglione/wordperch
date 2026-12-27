import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/catalog.dart';
import '../data/reader_link.dart';
import '../data/setup.dart';
import '../data/wordperch_accounts.dart';
import '../domain/account_rules.dart';
import '../domain/code_commands.dart';
import '../kit.dart';
import '../ui/readable_text.dart';
import '../ui/scan_code.dart';
import '../ui/wp_glyph.dart';
import 'account_enrollment.dart';
import 'admin/code_commands.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'market/part.dart';
import 'perch/look.dart';
import 'setup/phone_setup.dart';
import 'setup/problem.dart';

bool phoneSetup(BuildContext context, Access access) =>
    displayOf(context).mobile || !access.browser;

class SetupPage extends StatefulWidget {
  const SetupPage(
    this.access, {
    required this.reading,
    required this.done,
    required this.openAdmin,
    this.onCancelRecovery,
    this.later,
    this.changeServer,
    this.code,
    this.begun = false,
    super.key,
  });
  final VoidCallback? later, changeServer;
  final String? code;
  final Access access;
  final bool reading, begun;
  final ValueChanged<ReaderIdentity?> done;
  final VoidCallback openAdmin;
  final VoidCallback? onCancelRecovery;
  @override
  State<SetupPage> createState() => _SetupPageState();
}

class _SetupPageState extends State<SetupPage> {
  late final state = SetupSession(
    widget.access,
    reading: widget.reading,
    code: widget.code,
  );
  @override
  void initState() {
    super.initState();
    unawaited(state.refresh());
  }

  @override
  void dispose() {
    state.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => PopScope<void>(
    onPopInvokedWithResult: (popped, _) {
      if (popped &&
          state.step == 'recover' &&
          !state.busy &&
          state.failure == null) {
        widget.onCancelRecovery?.call();
      }
    },
    child: phoneSetup(context, widget.access)
        ? ListenableBuilder(
            listenable: state,
            builder: (_, _) => PerchLook(
              child: PhoneSetup(
                state,
                begun: widget.begun,
                done: widget.done,
                later: widget.later,
                openAdmin: widget.openAdmin,
                changeServer: widget.changeServer,
              ),
            ),
          )
        : _page(context),
  );

  Widget _page(BuildContext context) => Scaffold(
    body: DecoratedBox(
      decoration: !Tones.of(context).isDark
          ? BoxDecoration(color: Tones.of(context).canvas)
          : const BoxDecoration(
              gradient: RadialGradient(
                center: Alignment.topLeft,
                radius: 1.35,
                colors: [Color(0xff38281f), base],
              ),
            ),
      child: SafeArea(
        child: ListenableBuilder(
          listenable: state,
          builder: (c, _) {
            final step = state.step;
            final narrow = MediaQuery.sizeOf(c).width < 540;
            return Column(
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(12, 10, 18, 8),
                  child: Row(
                    children: [
                      if (Navigator.canPop(context))
                        BackButton(
                          style: narrow
                              ? IconButton.styleFrom(
                                  minimumSize: const Size(44, 44),
                                  visualDensity: VisualDensity.standard,
                                )
                              : null,
                          onPressed: state.busy
                              ? null
                              : () => Navigator.maybePop(context),
                        ),
                      Expanded(
                        child: Text(
                          widget.access.api.server.authority,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),
                if (state.busy) const LinearProgressIndicator(),
                Expanded(
                  child: Center(
                    child: SingleChildScrollView(
                      key: ValueKey(step),
                      padding: EdgeInsets.all(narrow ? 22 : 42),
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 580),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (setupSteps.contains(step)) ...[
                              Wrap(
                                spacing: 16,
                                runSpacing: 8,
                                children: [
                                  for (final item in setupSteps)
                                    Semantics(
                                      selected: step == item,
                                      child: text(
                                        '${state.status(item) == 'done' ? '✓ ' : ''}${setupStepName(context.words, item)}',
                                        narrow ? 13 : onPhone(context, 15, 16),
                                        bold: item == step,
                                        color: item == step ? gold : muted,
                                      ),
                                    ),
                                ],
                              ),
                              gap(30),
                            ],
                            if (state.failure case final failure?) ...[
                              Semantics(
                                liveRegion: true,
                                child: Text(
                                  setupProblem(context.words, failure),
                                  style: TextStyle(
                                    color: Tones.of(context).notice,
                                  ),
                                ),
                              ),
                              gap(16),
                            ],
                            AbsorbPointer(
                              absorbing: state.busy,
                              child: _Step(
                                state,
                                widget.done,
                                widget.openAdmin,
                                key: ValueKey(step),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    ),
  );
}

class _Step extends StatefulWidget {
  const _Step(this.state, this.done, this.openAdmin, {super.key});
  final SetupSession state;
  final ValueChanged<ReaderIdentity?> done;
  final VoidCallback openAdmin;
  @override
  State<_Step> createState() => _StepState();
}

class _StepState extends State<_Step> {
  Future<void> _connect(String address, String key) async {
    var ready = true;
    try {
      ready = await addPartById(context, session.api, kavitaPlugin);
    } on Object {
      ready = true;
    }
    if (ready && mounted) await session.connect(address, key);
  }

  SetupSession get session => widget.state;
  String? invited;
  late final name = TextEditingController(
    text: session.step == 'library'
        ? session.address ?? session.overview['kavitaOrigin'] as String? ?? ''
        : '',
  );
  late final secret = TextEditingController(
    text: session.step == 'owner' ? session.code : '',
  );
  @override
  void dispose() {
    name.dispose();
    secret.dispose();
    super.dispose();
  }

  Widget field(String label, {bool private = false, bool address = false}) =>
      TextField(
        controller: private ? secret : name,
        obscureText: private,
        autocorrect: false,
        enableSuggestions: !private,
        enabled: !session.busy,
        keyboardType: address ? TextInputType.url : TextInputType.text,
        decoration: InputDecoration(labelText: label),
        onChanged: (_) => setState(() {}),
      );
  List<Widget> heading(String title, String detail) => [
    Semantics(
      header: true,
      child: text(title, 32, weight: FontWeight.w600, phone: PhoneText.title),
    ),
    gap(12),
    Text(
      detail,
      style: TextStyle(
        fontSize: 17,
        color: Tones.of(context).secondary,
        height: 1.42,
      ),
    ),
    gap(22),
  ];
  Widget primary(String label, VoidCallback? run) => FilledButton(
    onPressed: session.busy ? null : run,
    style: FilledButton.styleFrom(minimumSize: const Size(56, 48)),
    child: Text(label, textAlign: TextAlign.center),
  );
  Future<void> invite(String who) async {
    try {
      final code = await WordPerchAccounts(session.api).invite(who);
      if (!mounted) return;
      setState(() {
        invited = accountInvitationUrl(session.api, code);
        name.clear();
      });
    } on Object catch (error) {
      if (mounted) toast(context, setupProblem(context.words, error));
    }
  }

  Widget skip() => TextButton(
    onPressed: () => session.move('skip', session.step),
    child: Text(context.words.setupSkipForNow),
  );
  @override
  Widget build(BuildContext context) {
    final s = session, step = s.step;
    final who = name.text.trim(), key = secret.text.trim();
    final recover = step == 'recover';
    final found = s.found;
    final titles = found?['titles'] as List? ?? const <String>[];
    final count = found?['books'] ?? s.overview['books'];
    final result = <Widget>[];
    switch (step) {
      case 'welcome':
        result.addAll([
          ...heading(
            context.words.setupWelcomeTitle,
            context.words.connectSetupAbout,
          ),
          for (final line in [
            context.words.setupWelcomeLineOwner,
            context.words.setupPhoneAccount,
            context.words.serverAddBooks,
            context.words.setupWelcomeLinePreview,
            context.words.setupWelcomeLineInvite,
            context.words.setupReadTitle,
          ].indexed)
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: Text('${line.$1 + 1}'),
              title: Text(line.$2),
            ),
          gap(14),
          Text(context.words.setupWelcomeSkipNote),
          gap(18),
          primary(context.words.setupClaimTitle, () => s.show('owner')),
        ]);
      case 'owner':
      case 'recover':
        final credentials = [
          field(
            recover
                ? context.words.setupOwnerName
                : context.words.setupYourName,
          ),
          gap(12),
          field(context.words.clientServerCode, private: true),
        ];
        final commands = codeCommands(s.codeCommand, recover: recover);
        result.addAll([
          ...heading(
            recover
                ? context.words.setupOwnerSignInLabel
                : context.words.setupBecomeOwner,
            commands.length == 1
                ? context.words.setupPhoneOwnerRun
                : context.words.setupPhoneOwnerRunOne,
          ),
          CodeCommandText(commands),
          gap(20),
          ...credentials,
          gap(20),
          primary(
            recover
                ? context.words.setupSignInAsOwner
                : context.words.setupClaimServer,
            who.isNotEmpty && key.length == 43
                ? () async {
                    await s.claim(who, key);
                    if (mounted) secret.clear();
                  }
                : null,
          ),
        ]);
      case 'library':
        result.addAll([
          if (s.needsAccount) ...[
            ...heading(
              context.words.ownAccountTitle,
              context.words.ownAccountAbout,
            ),
            primary(
              context.words.finishAccountCreate,
              () => openEnrollment(
                context,
                s.access,
                EnrollmentKind.owner,
                made: () => unawaited(s.refresh()),
              ),
            ),
          ] else ...[
            ...heading(
              context.words.setupConnectKavitaTitle,
              context.words.connectSetupExisting,
            ),
            field(context.words.setupKavitaAddress, address: true),
            gap(12),
            field(context.words.adminReplaceKey, private: true),
            gap(20),
            primary(
              context.words.setupConnectLibraryTitle,
              who.isNotEmpty && key.isNotEmpty
                  ? () => unawaited(_connect(who, key))
                  : null,
            ),
            skip(),
          ],
        ]);
      case 'preview':
        final libraries = (found?['libraries'] as List? ?? const <String>[])
            .join(', ');
        final empty = found?['books'] == 0;
        result.addAll([
          ...heading(
            context.words.clientLibraryPreview,
            empty
                ? context.words.connectSetupNoBooks
                : [
                    if (count is! int)
                      context.words.setupPreviewConnected
                    else
                      context.words.settingsBooks(count, count),
                    if (libraries.isNotEmpty) libraries,
                  ].join(' · '),
          ),
          for (final title in titles)
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: const WpGlyph(Icons.menu_book_outlined),
              title: Text(title.toString()),
            ),
          if (count is int && titles.isNotEmpty && count > titles.length)
            Text(
              context.words.setupPreviewMore(
                count - titles.length,
                count - titles.length,
              ),
            ),
          gap(18),
          if (empty)
            primary(context.words.setupCheckAgain, s.check)
          else
            primary(
              context.words.setupContinue,
              () => s.move('done', 'preview'),
            ),
          TextButton(
            onPressed: () => s.show('library'),
            child: Text(context.words.setupConnectAgain),
          ),
          skip(),
        ]);
      case 'invite':
        result.addAll([
          ...heading(
            context.words.adminInviteReader,
            context.words.setupPhonePeopleNameNote,
          ),
          if (invited case final link?) ...[
            Center(
              child: ScanCode(
                link,
                context.words.setupPhoneInviteQr,
                side: 172,
              ),
            ),
            gap(12),
            ReadableText(link),
            gap(22),
          ],
          field(context.words.settingsUsername),
          gap(14),
          primary(
            context.words.setupInviteMake,
            validUsername(who) ? () => unawaited(invite(who)) : null,
          ),
          if (invited != null)
            TextButton(
              onPressed: s.refresh,
              child: Text(context.words.setupContinue),
            )
          else
            skip(),
        ]);
      case 'read':
        final signedIn = s.reading || s.reader != null;
        result.addAll([
          ...heading(
            context.words.setupReadTitle,
            signedIn
                ? context.words.connectSetupPick
                : context.words.signInAbout,
          ),
          primary(
            signedIn
                ? context.words.clientOpenLibrary
                : context.words.setupSignInToRead,
            () => widget.done(null),
          ),
          skip(),
        ]);
      case 'ready':
        result.addAll([
          ...heading(
            context.words.setupReadyTitle,
            context.words.connectSetupSkipped,
          ),
          for (final row in s.steps)
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(setupStepName(context.words, row['id'] as String)),
              trailing: row['state'] == 'skipped'
                  ? TextButton(
                      onPressed: () => s.move('resume', row['id'] as String),
                      child: Text(context.words.libraryBookResume),
                    )
                  : Text(
                      row['state'] == 'done'
                          ? context.words.commonDone
                          : context.words.settingsNotYet,
                    ),
            ),
          if (s.progress['dismissed'] != true &&
              s.steps.any((row) => row['state'] == 'skipped'))
            TextButton(
              onPressed: () => s.move('dismiss'),
              child: Text(context.words.clientDoneSettingUp),
            ),
          gap(18),
          primary(
            s.reading
                ? context.words.clientOpenLibrary
                : context.words.setupSignInToRead,
            () => widget.done(null),
          ),
          TextButton(
            onPressed: widget.openAdmin,
            child: Text(context.words.clientOpenAdministration),
          ),
        ]);
      default:
        if (s.failure != null) {
          result.add(primary(context.words.commonTryAgain, s.refresh));
        }
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: result,
    );
  }
}

String setupStepName(ReaderStrings w, String step) => switch (step) {
  'owner' => w.setupStepOwner,
  'library' => w.setupStepLibrary,
  'preview' => w.setupStepPreview,
  'invite' => w.setupStepInvite,
  'read' => w.setupStepRead,
  _ => '',
};
