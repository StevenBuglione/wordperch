import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/setup.dart';
import '../../domain/setup_plan.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../settings/phone_rows.dart';
import 'account_step.dart';
import 'ai_step.dart';
import 'books_step.dart';
import 'owner_step.dart';
import 'people_step.dart';
import 'problem.dart';
import 'step_page.dart';

enum _View { overview, owner, account, books, ai, people, ready }

class PhoneSetup extends StatefulWidget {
  const PhoneSetup(
    this.session, {
    required this.done,
    required this.openAdmin,
    this.later,
    this.changeServer,
    this.begun = false,
    super.key,
  });
  final SetupSession session;
  final ValueChanged<ReaderIdentity?> done;
  final VoidCallback openAdmin;
  final VoidCallback? later, changeServer;
  final bool begun;
  @override
  State<PhoneSetup> createState() => _PhoneSetupState();
}

class _PhoneSetupState extends State<PhoneSetup> {
  _View view = _View.overview;
  SetupSession get session => widget.session;

  @override
  void initState() {
    super.initState();
    if (widget.begun || session.code != null) view = _View.owner;
  }

  void show(_View next) {
    if (mounted) setState(() => view = next);
  }

  void finishLater() {
    final later = widget.later;
    later == null ? widget.done(null) : later();
  }

  void advance() {
    if (session.unclaimed || session.needsOwner) return show(_View.owner);
    if (session.needsAccount) return show(_View.account);
    if (session.progress['dismissed'] == true && view == _View.owner) {
      return show(_View.ready);
    }
    show(switch (session.plan.next) {
      SetupPart.owner || SetupPart.books => _View.books,
      SetupPart.ai => _View.ai,
      SetupPart.people => _View.people,
      null => _View.ready,
    });
  }

  Future<void> finished(SetupPart part, {bool skip = false}) async {
    Haptics.select();
    if (skip) {
      await session.move('skip', part == SetupPart.ai ? 'ai' : 'invite');
    } else if (part == SetupPart.books) {
      await session.move('done', 'preview');
    } else {
      await session.refresh();
    }
    if (mounted && session.failure == null) advance();
  }

  Future<void> open(SetupPart part) async {
    if (session.plan.of(part) == PartState.later) {
      await session.move('resume', switch (part) {
        SetupPart.books => 'library',
        SetupPart.ai => 'ai',
        _ => 'invite',
      });
      if (!mounted || session.failure != null) return;
    }
    if (part == SetupPart.owner) return advance();
    show(switch (part) {
      SetupPart.ai => _View.ai,
      SetupPart.people => _View.people,
      _ => _View.books,
    });
  }

  Future<void> close() async {
    await session.move('dismiss');
    if (mounted && session.failure == null) widget.done(null);
  }

  @override
  Widget build(BuildContext context) {
    void overview() => show(_View.overview);
    final page = switch (view) {
      _View.overview => _overview(context),
      _View.owner => OwnerStep(
        session,
        code: session.code,
        entered: advance,
        back: overview,
      ),
      _View.account => AccountStep(
        session,
        done: () => finished(SetupPart.owner),
        later: finishLater,
      ),
      _View.books => BooksStep(
        session,
        next: () => finished(SetupPart.books),
        later: finishLater,
        back: overview,
      ),
      _View.ai => AiStep(
        session,
        next: () => finished(
          SetupPart.ai,
          skip: session.plan.of(SetupPart.ai) != PartState.done,
        ),
        later: finishLater,
        back: overview,
        signIn: finishLater,
      ),
      _View.people => PeopleStep(
        session,
        next: (invited) => finished(
          SetupPart.people,
          skip: !invited && session.status('invite') != 'done',
        ),
        later: finishLater,
        back: overview,
      ),
      _View.ready => _ready(context),
    };
    return PopScope(
      canPop: view == _View.overview,
      onPopInvokedWithResult: (popped, _) {
        if (!popped &&
            !session.busy &&
            const {_View.owner, _View.ai, _View.people}.contains(view)) {
          overview();
        }
      },
      child: AnimatedSwitcher(
        duration: motion(context, 220),
        child: KeyedSubtree(key: ValueKey(view), child: page),
      ),
    );
  }

  Widget _overview(BuildContext context) {
    final w = context.words;
    final failure = session.failure;
    final loading = session.step == 'loading';
    final first = session.unclaimed || loading;
    return SetupStepPage(
      title: w.setupClaimTitle,
      about: w.setupPhoneAbout(session.api.server.authority),
      back: Navigator.canPop(context)
          ? () => Navigator.maybePop(context)
          : null,
      busy: session.busy,
      problem: failure == null ? null : setupProblem(w, failure),
      primary: loading && failure != null ? w.commonTryAgain : w.setupContinue,
      onPrimary: loading ? session.refresh : advance,
      secondary: first
          ? (widget.changeServer == null ? null : w.setupUseAnotherAddress)
          : w.setupPhoneLater,
      onSecondary: first ? widget.changeServer : finishLater,
      children: [
        PhoneGroup([
          for (final part in SetupPart.values) _row(w, part),
        ], indent: 64),
      ],
    );
  }

  Widget _row(ReaderStrings w, SetupPart part) {
    final plan = session.plan;
    final state = plan.of(part);
    final (title, note, tint, icon) = switch (part) {
      SetupPart.owner => (
        w.setupBecomeOwner,
        null,
        'readers',
        Icons.person_outline,
      ),
      SetupPart.books => (
        w.setupPhoneBooks,
        null,
        'libraries',
        Icons.library_books_outlined,
      ),
      SetupPart.ai => (
        w.setupPhoneAi,
        w.setupPhoneOptional,
        'intelligence',
        Icons.auto_awesome,
      ),
      SetupPart.people => (
        w.setupPhonePeople,
        w.setupPhoneOptional,
        'devices',
        Icons.group_outlined,
      ),
    };
    return Semantics(
      value: state == PartState.done ? w.setupPhoneDone : null,
      child: PhoneRow(
        title,
        subtitle: state == PartState.done ? null : note,
        leading: PreferenceIcon(tint, icon),
        disclosure: state != PartState.done,
        trailing: state == PartState.done
            ? WpGlyph(
                Icons.check_circle,
                size: 24,
                color: PerchLook.accent(context),
              )
            : null,
        onTap: session.busy || !plan.canOpen(part) || session.unclaimed
            ? null
            : () => open(part),
      ),
    );
  }

  Widget _ready(BuildContext context) {
    final w = context.words;
    final failure = session.failure;
    return SetupStepPage(
      title: w.setupReadyTitle,
      about: w.setupPhoneReadyAbout,
      busy: session.busy,
      problem: failure == null ? null : setupProblem(w, failure),
      primary: session.reader == null && !session.reading
          ? w.setupSignInToRead
          : w.setupStartReading,
      onPrimary: close,
      secondary: displayOf(context).mobile
          ? w.setupPhoneOpenServer
          : w.clientOpenAdministration,
      onSecondary: widget.openAdmin,
      children: [
        PhoneGroup([
          for (final part in SetupPart.values) _row(w, part),
        ], indent: 64),
      ],
    );
  }
}
