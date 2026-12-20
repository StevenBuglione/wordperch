import 'package:flutter/material.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/reader_link.dart';
import '../kit.dart';
import 'components.dart';
import 'cover_wall.dart';
import 'i18n/language.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'server_step.dart';
import 'session_host.dart';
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
  });
  final VoidCallback? changeServer;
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
  bool busy = false, invite = false;
  @override
  void initState() {
    super.initState();
    problem = widget.access.takeResult(entry.oidc ?? 'your identity provider');
    if (widget.invitation != null) {
      invite = true;
      invitation.text = widget.invitation!;
      if (form == AccessForm.external) form = AccessForm.password;
    }
  }

  String? problem;
  bool get signingIn => [AccessForm.password, AccessForm.key].contains(form);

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

  Future<void> submit() async {
    if (busy) return;
    setState(() {
      busy = true;
      problem = null;
    });
    try {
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
        if (form == AccessForm.wait) {
          problem = context.words.setupFinishWebNotYet;
        }
      }
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          problem = e is ApiFailure && (e.status == 401 || e.status == 400)
              ? context.words.accessRejected
              : humanError(e);
        });
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (form == AccessForm.wait) {
      final link = readerLink(widget.access.api, fragment: '/setup').toString();
      return FinishOnWeb(
        tv: widget.access.api.isDisplay,
        link: link,
        busy: busy,
        problem: problem,
        retry: submit,
        another: widget.changeServer,
      );
    }
    final provider = entry.oidc;
    final width = MediaQuery.sizeOf(context).width;
    final short = MediaQuery.sizeOf(context).height < 540;
    final split = short && width >= 660;
    final withKey = form == AccessForm.key;
    final secondary = width < 600
        ? TextButton.styleFrom(
            minimumSize: const Size(88, 44),
            padding: const EdgeInsets.symmetric(vertical: 9),
            visualDensity: VisualDensity.standard,
            foregroundColor: Tones.of(context).accent,
            textStyle: type(16, weight: FontWeight.w500),
          )
        : null;
    final heading = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            context.words.setupSigninTitle,
            short
                ? 24
                : width < 600
                ? 32
                : 36,
            tracking: -1,
            bold: true,
          ),
        ),
        gap(short ? 9 : 18),
        SignInServer(
          widget.access.api.server.authority,
          compact: split || width < 380,
          change: busy ? null : widget.changeServer,
        ),
        if (width >= 600 && !short) ...[
          gap(12),
          Text(
            !signingIn
                ? 'Sign in with your $provider account.'
                : withKey
                ? context.words.setupSigninKeyIntro
                : context.words.setupSigninPasswordIntro,
          ),
        ],
      ],
    );
    final fields = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (signingIn) ...[
          if (!withKey) ...[
            TextField(
              controller: label,
              enabled: !busy,
              textInputAction: TextInputAction.next,
              autocorrect: false,
              autofillHints: const [AutofillHints.username],
              decoration: InputDecoration(
                labelText: context.words.settingsUsername,
              ),
            ),
            gap(short ? 9 : 14),
          ],
          TextField(
            controller: secret,
            enabled: !busy,
            autocorrect: false,
            enableSuggestions: false,
            obscureText: true,
            autofillHints: withKey ? null : const [AutofillHints.password],
            textInputAction: invite
                ? TextInputAction.next
                : TextInputAction.done,
            onSubmitted: invite ? null : (_) => submit(),
            decoration: InputDecoration(
              labelText: withKey
                  ? context.words.clientKavitaAPIKey
                  : context.words.settingsPassword,
            ),
          ),
          if (invite) ...[
            gap(14),
            TextField(
              controller: invitation,
              enabled: !busy,
              autocorrect: false,
              decoration: InputDecoration(
                labelText: context.words.setupSigninInvitation,
              ),
              onSubmitted: (_) => submit(),
            ),
          ],
          gap(short ? 9 : 16),
        ],
        if (problem != null)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: text(problem!, 16, color: Tones.of(context).notice),
            ),
          ),
        if (busy)
          const Center(child: CircularProgressIndicator.adaptive())
        else ...[
          if (signingIn)
            action(
              context.words.optionsAccountSignIn,
              null,
              submit,
              primary: true,
            ),
          if (provider != null && widget.navigate != null) ...[
            gap(12),
            action(
              'Continue with $provider',
              null,
              () => widget.navigate!(widget.access.provider),
            ),
          ],
          if (entry.kavita || invite)
            TextButton(
              style: secondary,
              onPressed: () =>
                  choose(withKey ? AccessForm.password : AccessForm.key),
              child: Text(
                withKey
                    ? context.words.clientUseAPassword
                    : context.words.clientUseAKavitaAPIKey,
                textAlign: TextAlign.center,
              ),
            ),
          TextButton(
            style: secondary,
            onPressed: toggleInvitation,
            child: Text(
              invite
                  ? context.words.accessRemoveInvite
                  : context.words.clientIHaveAnInvitation,
              textAlign: TextAlign.center,
            ),
          ),
          if (widget.access.browser)
            TextButton(
              style: secondary,
              onPressed: () async {
                if (entry.admin) {
                  await showPage<void>(
                    context,
                    OwnerPage(widget.access),
                    location: ReaderLocation.admin,
                  );
                } else {
                  await showPage<void>(
                    context,
                    SetupPage(
                      widget.access,
                      reading: false,
                      done: (reader) => SessionHost.finish(context, reader),
                      openAdmin: () => showPage<void>(
                        context,
                        OwnerPage(widget.access),
                        location: ReaderLocation.admin,
                      ),
                    ),
                    location: ReaderLocation.setup,
                  );
                  if (context.mounted) SessionHost.finish(context);
                }
              },
              child: Text(
                entry.admin
                    ? context.words.clientAdministration
                    : context.words.setupOwnerSignInLabel,
                textAlign: TextAlign.center,
              ),
            ),
        ],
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
