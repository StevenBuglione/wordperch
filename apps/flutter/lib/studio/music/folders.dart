import '../../data/api.dart';

class SampleMusicFolders {
  SampleMusicFolders({bool chosen = true})
    : _folders = [
        if (chosen) ...[
          _folder('Albums', ready: 1284),
          _folder('Old drive', problem: 'folder_unavailable'),
          _folder('Piano', ready: 212, waiting: 428),
        ],
      ];
  static const plugin = 'wordperch-music-files';
  final List<Json> _folders;

  static Json _folder(
    String name, {
    int ready = 0,
    int waiting = 0,
    String? problem,
  }) => {
    'id': name,
    'directory': name,
    'ready': ready,
    'waiting': waiting,
    'unreadable': 0,
    'lookedAt': 1,
    'problem': ?problem,
  };

  Json get given => {
    'label': 'Music folders',
    'help':
        'Choose folders with MP3, M4A, FLAC, WAV, Ogg or Opus files. '
        'Playlists in them work too.',
    'reachable': true,
    'folders': _folders,
    'available': ['Audiobooks', 'Radio recordings', 'Sound effects'],
  };

  Json? reply(String method, String path, Object? input) {
    if (!path.startsWith('admin/plugins/$plugin/folders')) return null;
    if (method == 'POST' && input is Json && input['directory'] is String) {
      _folders.add({
        ..._folder(input['directory'] as String),
        'lookedAt': null,
      });
    } else if (method == 'DELETE') {
      final id = Uri.decodeComponent(path.split('/').last);
      _folders.removeWhere((folder) => folder['id'] == id);
    }
    return given;
  }
}
