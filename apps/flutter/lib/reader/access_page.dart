import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart' show ReaderIdentity;
import '../data/reader_link.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import '../ui/haptics.dart';
import 'account_enrollment.dart';
import 'components.dart';
import 'cover_wall.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'password_field.dart' show LoginFields;
import 'perch/account_step.dart';
import 'perch/director.dart';
import 'perch/look.dart';
import 'perch/page.dart';
import 'session_host.dart';
import 'settings/heading.dart';
import 'settings/version.dart';
import 'setup_page.dart';
import 'sign_in_help.dart';
import 'sign_in_words.dart';

class AccessPage extends StatefulWidget {
  const AccessPage(
    this.access,
    this.entry,
    this.open, {
    super.key,
    this.navigate,
    this.invitation,
    this.changeServer,
    this.resumeSetup,
    required this.perch,
  });
  final PerchDirector perch;
  final VoidCallback? changeServer, resumeSetup;
  final Access access;
  final Entrance entry;
  final String? invitation;
  final ValueChanged<ReaderIdentity> open;
  final ValueChanged<Uri>? navigate;
  @override
  State<AccessPage> createState() => _AccessPage();
}

class _AccessPage extends State<AccessPage> {
  late final Entrance entry = widget.entry;
  late String? problem = signInResult(
    shownWords,
    widget.access.takeResult(),
    entry.oidc ?? shownWords.connectProviderUnnamed,
  );
  final name = TextEditingController(), password = TextEditingController();
  final perched = GlobalKey<PerchPageState>();
  String? library;
  bool busy = false, proven = false;
  @override
  void initState() {
    super.initState();
    unawaited(recognise());
    if (accountCode(widget.invitation) case final code?) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          unawaited(enroll(EnrollmentKind.invitation, invitation: code));
        }
      });
    }
  }

  @override
  void dispose() {
    name.dispose();
    password.dispose();
    super.dispose();
  }

  Future<void> recognise() async {
    final found = await libraryName(widget.access.api);
    if (!mounted || found == null) return;
    setState(() => library = found);
    StyleScope.of(context)?.settings.nameServer(found);
  }

  Future<void> submit({bool passkey = false}) async {
    if (busy) return;
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      final accounts = WordPerchAccounts(widget.access.api);
      final reader = passkey
          ? await accounts.passkeySignIn()
          : await accounts.signIn(name.text, password.text);
      if (!mounted) return;
      if (!passkey) {
        setState(() => proven = true);
        await WidgetsBinding.instance.endOfFrame;
        if (!mounted) return;
      }
      perched.currentState?.bow();
      widget.open(reader);
    } on Object catch (e) {
      if (mounted) {
        Haptics.warning();
        final w = context.words;
        setState(
          () => problem = switch (e) {
            _ when passkey => w.signInPasskeyFailed,
            ApiFailure(status: 400 || 401) => w.signInWrong,
            _ => humanError(e),
          },
        );
        widget.perch.refuse();
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> enroll(EnrollmentKind kind, {String? invitation}) async {
    setState(() => problem = null);
    await openEnrollment(context, widget.access, kind, invitation: invitation);
  }

  Future<void> help() async {
    final way = await chooseSignInHelp(context, server: !entry.admin);
    if (!mounted || way == null) return;
    await switch (way) {
      SignInHelp.reset => enroll(EnrollmentKind.recover),
      SignInHelp.code => enroll(EnrollmentKind.code),
      SignInHelp.server => openServer(),
    };
  }

  Future<void> openServer() async {
    if (entry.admin) {
      await showPage<void>(
        context,
        OwnerPage(widget.access),
        location: ReaderLocation.admin,
      );
      return;
    }
    var cancelled = false;
    await openPreference<void>(
      context,
      SetupPage(
        widget.access,
        reading: false,
        onCancelRecovery: perchSignIn(context) ? () => cancelled = true : null,
        done: (reader) => SessionHost.finish(context, reader),
        openAdmin: () => showPage<void>(
          context,
          OwnerPage(widget.access),
          location: ReaderLocation.admin,
        ),
      ),
      location: ReaderLocation.setup,
    );
    if (mounted && !cancelled) SessionHost.finish(context);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final provider = entry.oidc;
    if (perchSignIn(context)) {
      return PerchAccountStep(
        widget.perch,
        page: perched,
        name: name,
        password: password,
        library:
            library ??
            StyleScope.of(context)?.settings.knownServerName ??
            w.phoneYourServer,
        address: serverPlace(widget.access.api.server),
        busy: busy,
        problem: problem,
        proven: proven,
        submit: submit,
        changeServer: widget.changeServer,
        invitation: () => unawaited(enroll(EnrollmentKind.invitation)),
        help: () => unawaited(help()),
        provider: provider == null || widget.navigate == null
            ? null
            : (
                w.setupSigninContinueWith(provider),
                () => widget.navigate!(widget.access.provider),
              ),
        others: [
          if (widget.resumeSetup case final resume?)
            (w.setupContinueSetup, resume),
          if (WordPerchAccounts(widget.access.api).passkeys)
            (w.signInPasskey, () => submit(passkey: true)),
          if (entry.admin) (w.phoneYourServer, () => unawaited(openServer())),
        ],
      );
    }
    final width = MediaQuery.sizeOf(context).width;
    final short = MediaQuery.sizeOf(context).height < 540;
    final split = short && width >= 660;
    InputDecoration field(String title) => InputDecoration(labelText: title);
    final secondary = width < 600
        ? TextButton.styleFrom(
            minimumSize: const Size(88, 44),
            padding: const EdgeInsets.symmetric(vertical: 9),
            visualDensity: VisualDensity.standard,
            foregroundColor: Tones.of(context).accent,
            textStyle: type(16, weight: FontWeight.w500),
          )
        : null;
    Widget link(String label, VoidCallback run) => TextButton(
      style: secondary,
      onPressed: busy ? null : run,
      child: Text(label, textAlign: TextAlign.center),
    );
    final heading = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            w.signInTitle,
            short
                ? 28
                : width < 600
                ? 34
                : 36,
            tracking: -1,
            weight: FontWeight.w600,
          ),
        ),
        gap(short ? 9 : 18),
        SignInServer(
          widget.access.api.server.authority,
          compact: split || width < 380,
          busy: busy,
          change: widget.changeServer,
        ),
        if (width >= 600 && !short) ...[gap(12), Text(w.signInAbout)],
      ],
    );
    final credentials = <Widget>[
      TextField(
        controller: name,
        enabled: !busy,
        textInputAction: TextInputAction.next,
        autocorrect: false,
        autofillHints: const [AutofillHints.username],
        decoration: field(w.settingsUsername),
      ),
      gap(short ? 9 : 14),
      TextField(
        controller: password,
        enabled: !busy,
        autocorrect: false,
        enableSuggestions: false,
        obscureText: true,
        autofillHints: const [AutofillHints.password],
        textInputAction: TextInputAction.done,
        onSubmitted: (_) => submit(),
        decoration: field(w.settingsPassword),
      ),
    ];
    final fields = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ...credentials,
        gap(short ? 9 : 16),
        if (problem case final message?)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: text(
                message,
                16,
                color: Tones.of(context).notice,
                phone: PhoneText.body,
              ),
            ),
          ),
        if (busy)
          const Center(child: CircularProgressIndicator.adaptive())
        else
          action(w.optionsAccountSignIn, null, submit, primary: true),
        if (provider != null && widget.navigate != null) ...[
          gap(12),
          ExcludeFocus(
            excluding: busy,
            child: IgnorePointer(
              ignoring: busy,
              child: action(
                w.setupSigninContinueWith(provider),
                null,
                () => widget.navigate!(widget.access.provider),
              ),
            ),
          ),
        ],
        gap(4),
        if (WordPerchAccounts(widget.access.api).passkeys)
          link(w.signInPasskey, () => submit(passkey: true)),
        link(w.clientIHaveAnInvitation, () {
          unawaited(enroll(EnrollmentKind.invitation));
        }),
        link(w.signInHelp, () => unawaited(help())),
        if (entry.admin) link(w.phoneYourServer, () => unawaited(openServer())),
      ],
    );
    return CoverWall(
      widget.access.api,
      Center(
        child: SingleChildScrollView(
          padding: EdgeInsets.symmetric(
            horizontal: 20,
            vertical: short ? 12 : 32,
          ),
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: split
                  ? 750
                  : width < 600
                  ? 410
                  : 466,
            ),
            child: GlassSurface(
              radius: 32,
              child: Padding(
                padding: EdgeInsets.all(short ? 16 : 24),
                child: LoginFields(
                  proven: proven,
                  child: split
                      ? Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(flex: 86, child: heading),
                            gap(24),
                            Expanded(flex: 100, child: fields),
                          ],
                        )
                      : Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [heading, gap(short ? 12 : 26), fields],
                        ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
