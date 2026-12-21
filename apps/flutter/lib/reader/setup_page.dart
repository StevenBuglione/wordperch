import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/catalog.dart';
import '../data/reader_link.dart';
import '../data/setup.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import '../ui/scan_code.dart';
import '../ui/wp_glyph.dart';
import 'account_enrollment.dart';
import 'i18n/language.dart';
import 'phone_sign_in.dart';
import 'settings/form_sheet.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';

class SetupPage extends StatefulWidget {
  const SetupPage(
    this.access, {
    required this.reading,
    required this.done,
    required this.openAdmin,
    this.onCancelRecovery,
    super.key,
  });
  final Access access;
  final bool reading;
  final ValueChanged<ReaderIdentity?> done;
  final VoidCallback openAdmin;
  final VoidCallback? onCancelRecovery;
  @override
  State<SetupPage> createState() => _SetupPageState();
}

class _SetupPageState extends State<SetupPage> {
  late final state = SetupSession(widget.access, reading: widget.reading);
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

  bool get phone => portraitSignIn(context);

  @override
  Widget build(BuildContext context) => PopScope<void>(
    onPopInvokedWithResult: (popped, _) {
      if (popped &&
          state.step == 'recover' &&
          !state.busy &&
          state.problem == null) {
        widget.onCancelRecovery?.call();
      }
    },
    child: _page(context),
  );

  Widget _page(BuildContext context) => Scaffold(
    body: DecoratedBox(
      decoration: phone || !Tones.of(context).isDark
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
                if (phone && Navigator.canPop(context))
                  ExcludeFocus(
                    excluding: state.busy,
                    child: IgnorePointer(
                      ignoring: state.busy,
                      child: SettingsHeading(
                        widget.access.api.server.authority,
                      ),
                    ),
                  )
                else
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
                            if (setupSteps.containsKey(step)) ...[
                              Wrap(
                                spacing: 16,
                                runSpacing: 8,
                                children: [
                                  for (final item in setupSteps.entries)
                                    Semantics(
                                      selected: step == item.key,
                                      child: text(
                                        '${state.status(item.key) == 'done' ? '✓ ' : ''}${item.value}',
                                        narrow ? 13 : 16,
                                        bold: item.key == step,
                                        color: item.key == step ? gold : muted,
                                      ),
                                    ),
                                ],
                              ),
                              gap(30),
                            ],
                            if (state.problem != null) ...[
                              Semantics(
                                liveRegion: true,
                                child: Text(
                                  state.problem!,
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
  SetupSession get session => widget.state;
  late final localAccounts = WordPerchAccounts(session.api).supported();
  late final name = TextEditingController(
    text: session.step == 'library'
        ? session.address ?? session.overview['kavitaOrigin'] as String? ?? ''
        : '',
  );
  final secret = TextEditingController();
  @override
  void dispose() {
    name.dispose();
    secret.dispose();
    super.dispose();
  }

  bool get phone => portraitSignIn(context);

  Widget field(
    String label, {
    bool private = false,
    bool address = false,
    bool grouped = false,
  }) => TextField(
    controller: private ? secret : name,
    obscureText: private,
    autocorrect: false,
    enableSuggestions: !private,
    enabled: !session.busy,
    keyboardType: address ? TextInputType.url : TextInputType.text,
    textInputAction: grouped && !private ? TextInputAction.next : null,
    decoration: grouped
        ? phoneCredential(context, label)
        : InputDecoration(labelText: label),
    onChanged: (_) => setState(() {}),
  );
  List<Widget> heading(String title, String detail) => [
    Semantics(
      header: true,
      child: text(
        title,
        32,
        weight: phone ? FontWeight.w700 : FontWeight.w600,
        tracking: phone ? -1 : 0,
      ),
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
    style: FilledButton.styleFrom(
      minimumSize: const Size(56, 48),
      backgroundColor: phone ? formAccent(Tones.of(context)) : null,
      foregroundColor: phone ? formInk(Tones.of(context)) : null,
      textStyle: phone ? type(19, weight: FontWeight.w600) : null,
      padding: phone
          ? const EdgeInsets.symmetric(horizontal: 16, vertical: 13)
          : null,
    ),
    child: Text(label, textAlign: TextAlign.center),
  );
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
    final code = s.invitation?['code'] as String?;
    final canRead = s.reading || s.canStart;
    final result = <Widget>[];
    switch (step) {
      case 'welcome':
        result.addAll([
          ...heading(
            context.words.setupWelcomeTitle,
            'Set up your household’s reading server in this browser.',
          ),
          for (final line in [
            'Become the owner with a code from your server',
            'Connect your Kavita library',
            'See what it found',
            'Invite the people you read with',
            'Open your first book',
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
            grouped: phone,
          ),
          if (!phone) gap(12),
          field(context.words.clientServerCode, private: true, grouped: phone),
        ];
        final command = SelectableText(
          'docker compose exec wordperch wordperch admin ${recover ? 'recover' : 'claim'}',
          style: TextStyle(
            fontFamily: 'monospace',
            color: Tones.of(context).ink,
          ),
        );
        result.addAll([
          ...heading(
            recover
                ? context.words.setupOwnerSignInLabel
                : context.words.setupBecomeOwner,
            'Run this on the server host for a one-time code.',
          ),
          if (phone)
            Container(
              decoration: pane(
                radius: 14,
                fill: Tones.of(context).surface(context),
              ),
              padding: const EdgeInsets.all(14),
              child: command,
            )
          else
            command,
          gap(20),
          if (phone) PhoneGroup(credentials) else ...[...credentials, gap(20)],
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
          if (!s.reading)
            FutureBuilder<bool>(
              future: localAccounts,
              builder: (context, status) => status.data == true
                  ? Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        ...heading(
                          'Start with WordPerch',
                          'Create your own reader account. You can connect a library later.',
                        ),
                        primary('Create a WordPerch account', () async {
                          await openEnrollment(
                            context,
                            s.access,
                            EnrollmentKind.owner,
                          );
                        }),
                        gap(24),
                      ],
                    )
                  : const SizedBox.shrink(),
            ),
          ...heading(
            context.words.setupConnectKavitaTitle,
            'Connect an existing library. WordPerch leaves the original books in place.',
          ),
          field(context.words.setupKavitaAddress, address: true),
          gap(12),
          field(context.words.adminReplaceKey, private: true),
          gap(20),
          primary(
            context.words.setupConnectLibraryTitle,
            who.isNotEmpty && key.isNotEmpty ? () => s.connect(who, key) : null,
          ),
          skip(),
        ]);
      case 'preview':
        final libraries = (found?['libraries'] as List? ?? const <String>[])
            .join(', ');
        final empty = found?['books'] == 0;
        result.addAll([
          ...heading(
            context.words.clientLibraryPreview,
            empty
                ? 'No books found. Check the libraries available to this account.'
                : [
                    if (count == null)
                      'Kavita is connected'
                    else
                      '$count books',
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
            Text('And ${count - titles.length} more'),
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
            'Each invitation works once with the reader’s own Kavita account.',
          ),
          if (code != null) ...[
            Center(
              child: ScanCode(
                invitationUrl(s.api, code),
                'Invitation QR code',
                side: 172,
              ),
            ),
            gap(12),
            SelectableText(invitationUrl(s.api, code)),
            gap(10),
            SelectableText(code),
            gap(22),
          ],
          field(context.words.adminInviteUsername),
          gap(14),
          primary(
            context.words.setupInviteMake,
            who.isNotEmpty && who.length <= 80
                ? () async {
                    await s.invite(who);
                    if (mounted && s.problem == null) setState(name.clear);
                  }
                : null,
          ),
          if (s.invitations > 0)
            TextButton(
              onPressed: s.refresh,
              child: Text(context.words.setupContinue),
            )
          else
            skip(),
        ]);
      case 'read':
        result.addAll([
          ...heading(
            context.words.setupReadTitle,
            s.reading
                ? 'Pick a book from your library.'
                : s.canStart
                ? 'Start reading with the Kavita account you just connected.'
                : 'Sign in with your own Kavita account.',
          ),
          primary(
            s.reading
                ? context.words.clientOpenLibrary
                : canRead
                ? context.words.setupStartReading
                : context.words.setupSignInToRead,
            () => s.canStart && !s.reading
                ? s.start(widget.done)
                : widget.done(null),
          ),
          skip(),
        ]);
      case 'ready':
        result.addAll([
          ...heading(
            context.words.setupReadyTitle,
            'You can come back to any steps you skipped.',
          ),
          for (final row in s.steps)
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(setupSteps[row['id']] ?? ''),
              trailing: row['state'] == 'skipped'
                  ? TextButton(
                      onPressed: () => s.move('resume', row['id'] as String),
                      child: Text(context.words.libraryBookResume),
                    )
                  : Text(row['state'] as String),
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
        if (s.problem != null) {
          result.add(primary(context.words.commonTryAgain, s.refresh));
        }
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: result,
    );
  }
}
