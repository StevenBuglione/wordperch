import 'package:material_ui/material_ui.dart';

import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/tool_page.dart';
import '../../catalog/jacket.dart';

const sharingPages = {
  Destination.sources,
  Destination.inbox,
  Destination.correct,
  Destination.syncPage,
  Destination.send,
  Destination.offline,
  Destination.transfer,
  Destination.automation,
  Destination.token,
  Destination.syncService,
  Destination.hidden,
  Destination.unlink,
  Destination.enrich,
};
const services = ['Kobo', 'KOReader', 'Hardcover', 'StoryGraph', 'Readwise'];

class Sharing extends StatelessWidget {
  const Sharing(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final link = c.link;
    final book = p.library.current.title;
    final service = services[p.pick('service')];
    final offline = p.on('offline:${p.library.book}');
    void download() => p.toggle('offline:${p.library.book}');
    return switch (page) {
      Destination.sources => ToolPage(
        d,
        'Libraries',
        'Your collections',
        'Choose which library takes priority when a title appears twice.',
        icon: Icons.local_library_outlined,
        controls: [
          ...c.choose('libraryOrder', [
            'Kavita · 6 books',
            'Local folder · 2 books',
          ]),
          link(Destination.linkLibrary, null, Icons.add),
          link(
            Destination.inbox,
            'Files, watched folders and transfers',
            Icons.add,
          ),
          link(Destination.match, 'One possible match', Icons.menu_book),
          link(Destination.fix, 'Library unavailable', Icons.cloud_off),
        ],
      ),
      Destination.inbox => ToolPage(
        d,
        'Import inbox',
        'One book to review',
        'Sample import · No files will be changed.',
        lead: Jacket(2, d.mobile ? 98 : 154),
        controls: [
          c.cycle('ingest', 'Source', [
            'Watched folder',
            'Upload',
            'Transfer from another reader',
          ]),
          c.quote('Orchard · EPUB', 'Ada Wren'),
          link(
            Destination.correct,
            'Check title and author',
            Icons.edit_outlined,
          ),
          link(
            Destination.match,
            'Review possible duplicates',
            Icons.menu_book,
          ),
          c.toggle('Added to library'),
          if (p.on('Added to library'))
            link(Destination.loading, null, null, 'View library'),
        ],
      ),
      Destination.correct => ToolPage(
        d,
        'Suggested changes',
        'Check the source',
        'Review the sample before changing any metadata.',
        icon: Icons.edit_outlined,
        controls: [
          c.quote(
            'Current title',
            p.on('Metadata') && p.on('Use title') ? 'Orchard' : 'Orchard_final',
          ),
          c.quote('From the title page', 'Orchard · Ada Wren'),
          c.toggle('Use title'),
          c.toggle('Use author'),
          c.toggle('Include suggested description'),
          c.button(
            p.on('Metadata') ? 'Undo' : 'Apply selected',
            () => p.toggle('Metadata'),
            p.on('Metadata') ? Icons.undo : Icons.check,
          ),
        ],
      ),
      Destination.syncPage => ToolPage(
        d,
        'Sync & offline',
        'Take it with you',
        'Keep a local copy and choose which services receive your reading activity.',
        icon: Icons.download,
        controls: [
          ToolRow(
            d,
            'Keep offline',
            download,
            subtitle: book,
            checked: offline,
          ),
          c.toggle('Sync notes and position', 'Home library'),
          c.heading('Connected services'),
          for (final (i, name) in services.indexed)
            ToolRow(
              d,
              name,
              () {
                p.choose('service', i);
                c.nav.go(Destination.syncService);
              },
              subtitle: p.on('done:Link $name')
                  ? 'Connected'
                  : 'Review sharing',
            ),
          link(Destination.offline, null, Icons.download),
          link(Destination.send, 'Share a copy', Icons.smartphone),
          link(
            Destination.move,
            'Resolve a changed edition',
            Icons.location_on_outlined,
          ),
        ],
      ),
      Destination.send => ToolPage(
        d,
        'Send a book',
        book,
        'Choose where a copy would go. This preview never sends files.',
        lead: Jacket(p.library.book, 120),
        controls: [
          ...c.choose('recipient', [
            'Kindle by email',
            'Kobo',
            'Reading tablet',
          ]),
          c.button(
            'Review transfer',
            () => p.toggle('Transfer'),
            Icons.visibility_outlined,
          ),
          if (p.on('Transfer'))
            c.note(
              'One book · No notes, highlights or private reading history.',
            ),
        ],
      ),
      Destination.transfer => ToolPage(
        d,
        'My data',
        'Import & export',
        'Review what’s included before making a copy.',
        icon: Icons.download,
        controls: [
          c.cycle('way', 'Direction', ['Export my data', 'Import a backup']),
          if (p.pick('way') == 0) ...[
            c.toggle('Include reading history'),
            c.toggle('Include saved discoveries'),
            link(
              Destination.exportPage,
              'Only selected highlights',
              Icons.highlight,
            ),
            c.confirm(
              'Prepare export',
              'Includes notes and highlights. Account secrets are always excluded.',
              'Sample export ready',
            ),
          ] else ...[
            c.quote('Sample backup', '18 notes   ·   2 conflicts'),
            link(Destination.conflict, 'Review differences', Icons.history),
            c.confirm(
              'Import matching notes',
              'Leave both conflicting drafts untouched.',
              '16 notes imported',
            ),
          ],
        ],
      ),
      Destination.automation => ToolPage(
        d,
        'Notes',
        'When I save a highlight',
        'Only new highlights from selected books are included.',
        icon: Icons.refresh,
        controls: [
          c.cycle('target', 'Destination', [
            'Markdown folder',
            'Readwise',
            'Webhook',
          ]),
          c.toggle('Include this book', book),
          c.confirm(
            'Enable rule',
            'Make one copy when a highlight is saved.',
            'Rule enabled',
          ),
          if (p.on('done:Enable rule'))
            link(Destination.outbox, 'View recent deliveries', Icons.history),
        ],
      ),
      Destination.token => ToolPage(
        d,
        'App access',
        'Reading tracker',
        'This example app has access to your bookshelf.',
        icon: Icons.lock_outline,
        controls: [
          c.toggle('Allow highlight access'),
          c.toggle('Allow reading progress'),
          c.confirm(
            'Remove access',
            'Future updates to this app would stop.',
            'Access removed',
          ),
        ],
      ),
      Destination.syncService => ToolPage(
        d,
        'Sharing',
        service,
        'Choose what this service can receive. Earlier copies may remain there.',
        icon: Icons.link,
        controls: [
          c.cycle('service', 'Service', services),
          c.toggle('$service progress'),
          c.toggle('$service highlights'),
          c.confirm(
            'Link $service',
            'Share only the selected fields.',
            '$service linked',
          ),
          link(
            Destination.move,
            'Review a position conflict',
            Icons.location_on_outlined,
          ),
        ],
      ),
      Destination.offline => ToolPage(
        d,
        'Downloads',
        'On this device',
        'The server keeps the original.',
        icon: Icons.download,
        controls: [
          ToolRow(
            d,
            book,
            download,
            subtitle: offline
                ? 'Available offline · 14 MB'
                : 'Ready to download',
            icon: Icons.menu_book,
            first: true,
          ),
          if (offline) link(Destination.page, 'Read offline', Icons.menu_book),
          link(Destination.outbox, 'Changes waiting to sync', Icons.cloud_off),
        ],
      ),
      Destination.hidden => ToolPage(
        d,
        'Household',
        p.on('Expired access') ? 'Loan expired' : 'Book unavailable',
        'Your place and private notes are still yours.',
        icon: Icons.lock_outline,
        controls: [
          c.toggle('Expired access'),
          link(Destination.books, 'Find my notes', Icons.edit_note),
          link(Destination.copies, 'Check other editions', Icons.menu_book),
        ],
      ),
      Destination.unlink => ToolPage(
        d,
        'Editions',
        'Separate two copies',
        'Both files will remain in your library.',
        controls: [
          c.quote('Home copy', 'Chapter 7   ·   3 notes'),
          c.quote('Travel copy', 'Page 84   ·   1 note'),
          link(
            Destination.move,
            'Decide where annotations belong',
            Icons.location_on_outlined,
          ),
          c.confirm(
            'Separate copies',
            'Keep original notes with their editions.',
            'Copies separated',
          ),
        ],
      ),
      Destination.enrich => ToolPage(
        d,
        'Source review',
        'Mae Linden',
        'A proposed biography for the author page.',
        icon: Icons.edit_outlined,
        controls: [
          c.quote(
            'From the jacket of The Last Light',
            'Mae Linden writes about the people who live and work along the river.',
          ),
          c.toggle('Use this biography'),
          c.toggle(
            'Include a licensed portrait',
            'Source and image permission required',
          ),
          c.toggle('Write metadata to file', 'Keep the original copy'),
          c.confirm(
            'Apply changes',
            'Keep a record of the original and source.',
            'Changes applied',
          ),
        ],
      ),
      _ => throw StateError('Unknown sharing step'),
    };
  }
}
