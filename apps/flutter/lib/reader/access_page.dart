import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/reader_link.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import '../ui/haptics.dart';
import '../ui/wp_glyph.dart';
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
  late Entrance entry = widget.entry;
  late AccessForm form = entry.form;
  final label = TextEditingController(),
      secret = TextEditingController(),
      invitation = TextEditingController();
  bool busy = false, invite = false, options = false;
  @override
  void initState() {
    super.initState();
    problem = widget.access.takeResult(entry.oidc ?? 'your identity provider');
    if (accountCode(widget.invitation) case final code?) {
      if (entry.wordPerch) {
        form = AccessForm.wordPerch;
        WidgetsBinding.instance.addPostFrameCallback((_) async {
          if (mounted) {
            await openEnrollment(
              context,
              widget.access,
              EnrollmentKind.invitation,
              invitation: code,
            );
          }
        });
      }
    } else if (widget.invitation != null &&
        (entry.kavita || !entry.wordPerch)) {
      invite = true;
      invitation.text = widget.invitation!;
      form = AccessForm.password;
    }
  }

  String? problem;
  bool get local => form == AccessForm.wordPerch;
  bool get signingIn =>
      local || [AccessForm.password, AccessForm.key].contains(form);

  @override
  void dispose() {
    label.dispose();
    secret.dispose();
    invitation.dispose();
    super.dispose();
  }

  void choose(AccessForm next) {
    FocusScope.of(context).unfocus();
    setState(() {
      form = next;
      label.clear();
      secret.clear();
      if (local) {
        invite = false;
        invitation.clear();
        options = false;
      }
      problem = null;
    });
  }

  void toggleInvitation() {
    FocusScope.of(context).unfocus();
    setState(() {
      invite = !invite;
      problem = null;
      invitation.clear();
      if (invite && form == AccessForm.external) {
        form = AccessForm.password;
      } else if (!invite &&
          !entry.kavita &&
          entry.form == AccessForm.external) {
        form = AccessForm.external;
        label.clear();
        secret.clear();
      }
    });
  }

  Future<void> submit({bool passkey = false}) async {
    if (busy) return;
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      if (local) {
        final accounts = WordPerchAccounts(widget.access.api);
        final reader = passkey
            ? await accounts.passkeySignIn()
            : await accounts.signIn(label.text, secret.text);
        if (mounted) widget.open(reader);
        return;
      }
      if (signingIn) {
        final reader = await Accounts(widget.access.api).signIn(
          key: form == AccessForm.key ? secret.text : '',
          username: form == AccessForm.password ? label.text : null,
          password: form == AccessForm.password ? secret.text : null,
          invitation: invite && invitation.text.trim().isNotEmpty
              ? invitation.text.trim()
              : null,
        );
        if (mounted) widget.open(reader);
        return;
      }
      final result = await widget.access.entrance();
      if (mounted) {
        entry = result;
        choose(entry.form);
      }
    } on Object catch (e) {
      if (mounted) {
        Haptics.warning();
        setState(() {
          problem = passkey
              ? 'Passkey sign-in didn’t finish. Try again or use your password.'
              : e is ApiFailure && (e.status == 401 || e.status == 400)
              ? context.words.accessRejected
              : humanError(e);
        });
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> enroll(EnrollmentKind kind) async {
    choose(AccessForm.wordPerch);
    await openEnrollment(context, widget.access, kind);
  }

  Future<void> openOwner() async {
    if (entry.admin) {
      await showPage<void>(
        context,
        OwnerPage(widget.access),
        location: ReaderLocation.admin,
      );
    } else {
      final phone = portraitSignIn(context);
      var cancelled = false;
      if (phone) {
        choose(entry.form);
        invite = false;
        invitation.clear();
      }
      await openPreference<void>(
        context,
        SetupPage(
          widget.access,
          reading: false,
          onCancelRecovery: phone ? () => cancelled = true : null,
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
  }

  @override
  Widget build(BuildContext context) {
    final provider = entry.oidc;
    final width = MediaQuery.sizeOf(context).width;
    final short = MediaQuery.sizeOf(context).height < 540;
    final split = short && width >= 660;
    final withKey = form == AccessForm.key;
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
    final heading = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            local
                ? 'Sign in to WordPerch'
                : entry.wordPerch && signingIn
                ? 'Sign in to Kavita'
                : context.words.setupSigninTitle,
            short
                ? 28
                : width < 600
                ? 34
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
        if (width >= 600 && !short) ...[
          gap(12),
          Text(
            !signingIn
                ? 'Sign in with your $provider account.'
                : local
                ? 'Use the account you created on this server.'
                : withKey
                ? context.words.setupSigninKeyIntro
                : context.words.setupSigninPasswordIntro,
          ),
        ],
      ],
    );
    final credentials = <Widget>[
      if (!withKey) ...[
        TextField(
          controller: label,
          enabled: !busy,
          textInputAction: TextInputAction.next,
          autocorrect: false,
          autofillHints: const [AutofillHints.username],
          decoration: field(context.words.settingsUsername),
        ),
        if (!phone) gap(short ? 9 : 14),
      ],
      TextField(
        controller: secret,
        enabled: !busy,
        autocorrect: false,
        enableSuggestions: false,
        obscureText: true,
        autofillHints: withKey ? null : const [AutofillHints.password],
        textInputAction: invite ? TextInputAction.next : TextInputAction.done,
        onSubmitted: invite ? null : (_) => submit(),
        decoration: field(
          withKey
              ? context.words.clientKavitaAPIKey
              : context.words.settingsPassword,
        ),
      ),
      if (invite) ...[
        if (!phone) gap(14),
        TextField(
          controller: invitation,
          enabled: !busy,
          autocorrect: false,
          decoration: field(context.words.setupSigninInvitation),
          onSubmitted: (_) => submit(),
        ),
      ],
    ];
    final fields = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (signingIn)
          if (phone)
            AnimatedSize(
              alignment: Alignment.topCenter,
              curve: curve,
              duration: motion(context, 230),
              child: PhoneGroup(credentials),
            )
          else ...[
            ...credentials,
            gap(short ? 9 : 16),
          ],
        if (problem != null)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: text(
                problem!,
                16,
                color: Tones.of(context).notice,
                phone: PhoneText.body,
              ),
            ),
          ),
        if (phone && signingIn)
          PhoneSignInButton(busy: busy, submit: submit)
        else if (busy)
          const Center(child: CircularProgressIndicator.adaptive())
        else if (signingIn)
          action(
            context.words.optionsAccountSignIn,
            null,
            submit,
            primary: true,
          ),
        if (phone) gap(9),
        if (widget.resumeSetup case final resume? when phone && !busy)
          TextButton(
            style: secondary,
            onPressed: resume,
            child: Text(context.words.setupContinueSetup),
          ),
        if (local && !busy) ...[
          if (WordPerchAccounts(widget.access.api).passkeys)
            TextButton.icon(
              style: secondary,
              onPressed: () => submit(passkey: true),
              icon: const WpGlyph(Icons.key_rounded),
              label: const Text('Use a passkey'),
            ),
          TextButton(
            style: secondary,
            onPressed: () => enroll(
              entry.admin ? EnrollmentKind.owner : EnrollmentKind.invitation,
            ),
            child: Text(
              entry.admin
                  ? 'Create a WordPerch account'
                  : context.words.clientIHaveAnInvitation,
            ),
          ),
          TextButton(
            style: secondary,
            onPressed: () => enroll(EnrollmentKind.recover),
            child: const Text('Reset password'),
          ),
        ],
        if (!busy || phone) ...[
          if (provider != null && widget.navigate != null) ...[
            gap(12),
            ExcludeFocus(
              excluding: busy,
              child: IgnorePointer(
                ignoring: busy,
                child: action(
                  context.words.setupSigninContinueWith(provider),
                  null,
                  () => widget.navigate!(widget.access.provider),
                ),
              ),
            ),
          ],
          if (phone &&
              !options &&
              !invite &&
              (local && (entry.kavita || widget.access.browser) ||
                  form == AccessForm.password))
            TextButton(
              style: secondary,
              onPressed: busy ? null : () => setState(() => options = true),
              child: Text(context.words.clientMoreSignInOptions),
            )
          else ...[
            if (entry.wordPerch && !local)
              TextButton(
                style: secondary,
                onPressed: busy ? null : () => choose(AccessForm.wordPerch),
                child: const Text('Use WordPerch instead'),
              ),
            if (local && entry.kavita)
              TextButton(
                style: secondary,
                onPressed: busy ? null : () => choose(AccessForm.password),
                child: const Text('Use a Kavita password'),
              ),
            if (entry.kavita || invite)
              TextButton(
                style: secondary,
                onPressed: busy
                    ? null
                    : () => choose(
                        withKey ? AccessForm.password : AccessForm.key,
                      ),
                child: Text(
                  withKey
                      ? context.words.clientUseAPassword
                      : context.words.clientUseAKavitaAPIKey,
                  textAlign: TextAlign.center,
                ),
              ),
            if (!local)
              TextButton(
                style: secondary,
                onPressed: busy ? null : toggleInvitation,
                child: Text(
                  invite
                      ? context.words.accessRemoveInvite
                      : context.words.clientIHaveAnInvitation,
                  textAlign: TextAlign.center,
                ),
              ),
            if (widget.access.browser)
              TextButton(
                style: phone
                    ? secondary?.copyWith(
                        foregroundColor: WidgetStatePropertyAll(
                          Tones.of(context).secondary,
                        ),
                      )
                    : secondary,
                onPressed: busy ? null : openOwner,
                child: Text(
                  entry.admin
                      ? context.words.clientAdministration
                      : context.words.setupOwnerSignInLabel,
                  textAlign: TextAlign.center,
                ),
              ),
          ],
        ],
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
                padding: EdgeInsets.all(
                  short ? 16 : onPhone(context, UiEdge.page, 24),
                ),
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
