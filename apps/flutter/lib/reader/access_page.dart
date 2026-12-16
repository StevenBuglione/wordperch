import 'i18n/language.dart';
import '../data/reader_link.dart';
import 'session_host.dart';
import 'setup_page.dart';
import 'cover_wall.dart';
import '../ui/scan_code.dart';
import 'package:flutter/material.dart';
import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'components.dart';
import 'owner_page.dart';

class AccessPage extends StatefulWidget {
  const AccessPage(
    this.access,
    this.entry,
    this.open, {
    super.key,
    this.navigate,
    this.invitation,
    this.changeServer,
    this.retrySetup,
    this.setupMessage,
  });
  final VoidCallback? changeServer;
  final VoidCallback? retrySetup;
  final String? setupMessage;
  final Access access;
  final Entrance entry;
  final String? invitation;
  final ValueChanged<ReaderIdentity> open;
  final ValueChanged<Uri>? navigate;
  @override
  State<AccessPage> createState() => _AccessPage();
}

class _AccessPage extends State<AccessPage> {
  late var entry = widget.entry;
  late var form = entry.form;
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
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          problem = e is ApiFailure && (e.status == 401 || e.status == 400)
              ? 'Check your details and try again.'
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
      return Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Column(
            children: [
              text(context.words.setupFinishWebTitle, 26, bold: true),
              gap(20),
              Text(context.words.clientOpenTheSetupAddressInABrowser),
              gap(14),
              ScanCode(link, 'Open server setup'),
              gap(12),
              SelectableText(link),
              if (widget.setupMessage case final message?)
                Semantics(liveRegion: true, child: Text(message)),
              if (problem != null) Text(problem!),
              gap(12),
              if (!busy)
                action(
                  context.words.settingsCheckAgain,
                  Icons.refresh,
                  widget.retrySetup ?? submit,
                  first: true,
                ),
              if (widget.changeServer != null)
                TextButton(
                  onPressed: widget.changeServer,
                  child: Text(context.words.appChangeServer),
                ),
            ],
          ),
        ),
      );
    }
    final provider = entry.oidc;
    final width = MediaQuery.sizeOf(context).width;
    final short = MediaQuery.sizeOf(context).height < 540;
    final split = short && width >= 660;
    final withKey = form == AccessForm.key;
    final heading = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (!short || split) ...[
          text('WordPerch', 15, bold: true, color: muted),
          gap(10),
        ],
        Semantics(
          header: true,
          child: text(
            context.words.setupSigninTitle,
            short
                ? 24
                : width < 600
                ? 28
                : 31,
            bold: true,
          ),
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
            onSubmitted: (_) => submit(),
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
            child: Text(problem!, style: const TextStyle(color: gold)),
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
              onPressed: () =>
                  choose(withKey ? AccessForm.password : AccessForm.key),
              child: Text(
                withKey
                    ? context.words.clientUseAPassword
                    : context.words.clientUseAKavitaAPIKey,
              ),
            ),
          if (!invite)
            TextButton(
              onPressed: () => setState(() {
                invite = true;
                if (form == AccessForm.external) form = AccessForm.password;
              }),
              child: Text(context.words.clientIHaveAnInvitation),
            ),
          if (widget.changeServer != null)
            TextButton(
              onPressed: widget.changeServer,
              child: Text(context.words.appChangeServer),
            ),
          if (widget.access.browser)
            TextButton(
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
                  ? 362
                  : 400,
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
    );
  }
}
