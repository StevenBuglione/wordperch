import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart' show ReaderIdentity;
import '../data/reader_link.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import 'account_enrollment.dart';
import 'components.dart';
import 'cover_wall.dart';
import 'i18n/language.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'phone_sign_in.dart';
import 'session_host.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';
import 'settings/version.dart';
import 'setup_page.dart';
import 'sign_in_help.dart';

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
  });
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
  late String? problem = widget.access.takeResult(
    entry.oidc ?? 'your identity provider',
  );
  final name = TextEditingController(), password = TextEditingController();
  bool busy = false;
  @override
  void initState() {
    super.initState();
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
      if (mounted) widget.open(reader);
    } on Object catch (e) {
      if (mounted) {
        final w = context.words;
        setState(
          () => problem = switch (e) {
            _ when passkey => w.signInPasskeyFailed,
            ApiFailure(status: 400 || 401) => w.signInWrong,
            _ => humanError(e),
          },
        );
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
        onCancelRecovery: portraitSignIn(context)
            ? () => cancelled = true
            : null,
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
    final width = MediaQuery.sizeOf(context).width;
    final short = MediaQuery.sizeOf(context).height < 540;
    final split = short && width >= 660;
    final phone = portraitSignIn(context);
    InputDecoration field(String title) => phone
        ? phoneCredential(context, title)
        : InputDecoration(labelText: title);
    final secondary = width < 600
        ? TextButton.styleFrom(
            minimumSize: const Size(88, 44),
            splashFactory: phone ? NoSplash.splashFactory : null,
            overlayColor: phone ? Tones.of(context).secondary : null,
            padding: const EdgeInsets.symmetric(vertical: 9),
            visualDensity: VisualDensity.standard,
            foregroundColor: Tones.of(context).accent,
            textStyle: type(phone ? 17 : 16, weight: FontWeight.w500),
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
                ? 24
                : width < 600
                ? 32
                : 36,
            tracking: -1,
            weight: phone ? FontWeight.w700 : FontWeight.w600,
            height: phone ? 1.13 : 1.26,
          ),
        ),
        gap(
          short
              ? 9
              : phone
              ? 8
              : 18,
        ),
        SignInServer(
          widget.access.api.server.authority,
          compact: split || width < 380,
          inline: phone,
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
      if (!phone) gap(short ? 9 : 14),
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
        if (phone)
          PhoneGroup(credentials)
        else ...[
          ...credentials,
          gap(short ? 9 : 16),
        ],
        if (problem case final message?)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: text(message, 16, color: Tones.of(context).notice),
            ),
          ),
        if (phone)
          PhoneSignInButton(busy: busy, submit: submit)
        else if (busy)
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
        gap(phone ? 9 : 4),
        if (widget.resumeSetup case final resume? when phone)
          link(w.setupContinueSetup, resume),
        if (WordPerchAccounts(widget.access.api).passkeys)
          link(w.signInPasskey, () => submit(passkey: true)),
        link(w.clientIHaveAnInvitation, () {
          unawaited(enroll(EnrollmentKind.invitation));
        }),
        link(w.signInHelp, () => unawaited(help())),
        if (entry.admin) link(w.phoneYourServer, () => unawaited(openServer())),
      ],
    );
    if (phone) {
      return CoverWall(
        widget.access.api,
        PhoneSignIn(heading: heading, fields: fields),
        artHeight:
            PhoneSignIn.topInset(context) + MediaQuery.paddingOf(context).top,
      );
    }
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
                child: AutofillGroup(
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
