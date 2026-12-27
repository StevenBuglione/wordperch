import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart';
import '../../data/browse.dart' show CollectionDetail;
import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import '../../domain/wire_values.dart' show ApiFailure;
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/lifted_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/sendable_picture.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'biography_editor.dart';

enum AuthorChange {
  choosePicture,
  foundPicture,
  writeBiography,
  foundBiography,
  removePicture,
  removeBiography,
}

String foundPicture(ReaderStrings words, AdminAuthor? author) =>
    switch (author?.found?.portrait?.name_) {
      final source? => words.libraryUsePictureFrom(source),
      null => words.libraryUseFoundPicture,
    };

String foundBiography(ReaderStrings words, AdminAuthor? author) =>
    switch (author?.found?.biography?.name_) {
      final source? => words.libraryUseBiographyFrom(source),
      null => words.libraryUseFoundBiography,
    };

class AuthorChanges {
  const AuthorChanges(this.known, this.run);
  final AdminAuthor known;
  final ValueChanged<AuthorChange> run;

  bool get ownPicture => known.choices.portrait == AuthorChoicesPortrait.own;
  bool get ownBiography =>
      known.choices.biography == AuthorChoicesBiography.own;

  List<GlassMenuItem<AuthorChange>?> items(ReaderStrings words) => [
    GlassMenuItem(
      AuthorChange.choosePicture,
      words.libraryChoosePicture,
      Icons.image_outlined,
    ),
    if (known.choices.portrait != AuthorChoicesPortrait.found)
      GlassMenuItem(
        AuthorChange.foundPicture,
        foundPicture(words, known),
        Icons.restore,
      ),
    null,
    GlassMenuItem(
      AuthorChange.writeBiography,
      ownBiography ? words.libraryEditBiography : words.libraryWriteBiography,
      Icons.edit_outlined,
    ),
    if (known.choices.biography != AuthorChoicesBiography.found)
      GlassMenuItem(
        AuthorChange.foundBiography,
        foundBiography(words, known),
        Icons.restore,
      ),
    if (known.portrait != null || known.biography != null) null,
    if (known.portrait != null)
      GlassMenuItem(
        AuthorChange.removePicture,
        words.libraryRemovePicture,
        Icons.delete_outline,
        destructive: true,
      ),
    if (known.biography != null)
      GlassMenuItem(
        AuthorChange.removeBiography,
        words.libraryRemoveBiography,
        Icons.delete_outline,
        destructive: true,
      ),
  ];

  Future<void> hold(
    BuildContext context,
    Widget lifted, {
    EdgeInsets? room,
  }) async {
    final words = context.words;
    final chosen = await showLiftedMenu<AuthorChange>(
      context,
      dismiss: words.commonClose,
      items: items(words),
      lifted: lifted,
      ground: Tones.of(context).canvas,
      room: room ?? const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
    );
    if (chosen != null) run(chosen);
  }
}

class AuthorChangeButton extends StatelessWidget {
  const AuthorChangeButton(this.changes, {this.inBar = false, super.key});
  final AuthorChanges changes;
  final bool inBar;

  @override
  Widget build(BuildContext context) => GlassMenuButton<AuthorChange>(
    label: context.words.libraryChangeAuthor,
    items: changes.items(context.words),
    choose: (change) {
      if (!inBar) Navigator.pop(context);
      changes.run(change);
    },
    child: inBar
        ? GlassSurface(child: _dots(context))
        : DecoratedBox(
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: tabFill(Tones.of(context)),
            ),
            child: _dots(context),
          ),
  );

  Widget _dots(BuildContext context) => SizedBox.square(
    dimension: 44,
    child: Center(
      child: WpGlyph(Icons.more_horiz, size: 22, color: Tones.of(context).ink),
    ),
  );
}

class AuthorDesk extends StatefulWidget {
  const AuthorDesk(this.session, this.author, this.builder, {super.key});
  final LibrarySession session;
  final CollectionDetail author;
  final Widget Function(BuildContext context, AuthorChanges? changes) builder;

  @override
  State<AuthorDesk> createState() => _AuthorDeskState();
}

class _AuthorDeskState extends State<AuthorDesk> {
  late final _calls = ApiCalls(widget.session.api);
  AdminAuthor? _known;
  String? _draft;
  bool _busy = false;

  String get _id => widget.author.id;

  static (String?, String?) _shown(CollectionDetail author) =>
      (author.portrait?.version, author.biography?.text);

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void didUpdateWidget(AuthorDesk old) {
    super.didUpdateWidget(old);
    if (_known != null && _shown(old.author) != _shown(widget.author)) {
      unawaited(_look());
    }
  }

  Future<void> _look() async {
    try {
      if (widget.session.offline || !await widget.session.admin) return;
      final known = await _calls.adminAuthor(id: _id);
      if (mounted) setState(() => _known = known);
    } on Object catch (_) {
      return;
    }
  }

  Future<void> _run(AuthorChange change) async {
    if (_busy || !mounted) return;
    _busy = true;
    try {
      await _apply(change);
    } on Object catch (error) {
      if (mounted) toast(context, _said(error));
    } finally {
      _busy = false;
    }
  }

  String _said(Object error) => switch (error) {
    ApiFailure(code: 'invalid_portrait' || 'request_too_large') =>
      context.words.libraryPictureRefused,
    _ => humanError(error),
  };

  void _took(AdminAuthor known) {
    if (!mounted) return;
    setState(() => _known = known);
    widget.session.refresh();
  }

  Future<void> _apply(AuthorChange change) async {
    final words = context.words;
    switch (change) {
      case AuthorChange.choosePicture:
        await _choosePicture();
      case AuthorChange.foundPicture:
        if (!await _sure((w) => foundPicture(w, _known), picture: true)) return;
        _took(await _calls.adminAuthorPortraitFound(id: _id));
        if (mounted && _known?.portrait == null) {
          toast(context, words.libraryNoPictureFound);
        }
      case AuthorChange.removePicture:
        if (!await _sure((w) => w.libraryRemovePicture, picture: true)) return;
        _took(await _calls.adminAuthorPortraitRemove(id: _id));
      case AuthorChange.writeBiography:
        await _write();
      case AuthorChange.foundBiography:
        if (!await _sure((w) => foundBiography(w, _known))) return;
        _took(await _calls.adminAuthorBiographyFound(id: _id));
        if (mounted && _known?.biography == null) {
          toast(context, words.libraryNoBiographyFound);
        }
      case AuthorChange.removeBiography:
        if (!await _sure((w) => w.libraryRemoveBiography)) return;
        _took(await _calls.adminAuthorBiographyRemove(id: _id));
    }
  }

  Future<bool> _sure(Worded title, {bool picture = false}) async {
    final choices = _known?.choices;
    final own = picture
        ? choices?.portrait == AuthorChoicesPortrait.own
        : choices?.biography == AuthorChoicesBiography.own;
    if (!own) return true;
    final yes = await confirmChange(
      context,
      (words) => '${title(words)}?',
      (words) =>
          picture ? words.libraryOwnPictureGoes : words.libraryOwnBiographyGoes,
      (words) => words.libraryShelfDelete,
    );
    return yes && mounted;
  }

  Future<void> _choosePicture() async {
    final chosen = await pickPicture();
    if (chosen == null || !mounted) return;
    final picture = await sendablePicture(chosen);
    if (!mounted) return;
    if (picture == null) {
      toast(context, context.words.libraryPictureRefused);
      return;
    }
    _took(await _calls.adminAuthorPortraitReplace(id: _id, bytes: picture));
  }

  Future<void> _write() async {
    final own = switch (_known) {
      AdminAuthor(
        choices: AuthorChoices(biography: AuthorChoicesBiography.own),
        :final biography?,
      ) =>
        biography,
      _ => null,
    };
    final saved = await showBiographyEditor(
      context,
      name: widget.author.name,
      saved: own?.text,
      draft: _draft,
      keep: (draft) => _draft = draft,
      save: (text) => _calls.adminAuthorBiographyReplace(
        id: _id,
        body: AuthorBiographyText(text: text, language: own?.language),
      ),
    );
    if (saved == null) return;
    _draft = null;
    _took(saved);
  }

  @override
  Widget build(BuildContext context) =>
      widget.builder(context, switch (_known) {
        final known? when !widget.session.offline => AuthorChanges(
          known,
          (change) => unawaited(_run(change)),
        ),
        _ => null,
      });
}
