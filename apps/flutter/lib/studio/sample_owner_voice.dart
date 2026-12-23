import '../data/api.dart';

const _name = 'Antigravity';

const Json _asked = {
  'id': 'sample-antigravity',
  'name': _name,
  'provider': 'Google',
  'reason':
      'Google’s terms don’t mention starting Antigravity’s voice this way, so only the person who runs this server can use it, with their own account.',
  'points': [
    'While you talk, your voice goes to Google. WordPerch saves what you both say in your chat, but never the sound.',
    'WordPerch starts Antigravity’s voice by typing its voice command into the program for you. Google’s terms don’t mention this way of using it.',
    'Google could suspend your access to Antigravity because of it.',
    'People at Google may review what you say and the answers. Google asks you separately whether it may also use them to improve Antigravity.',
  ],
  'version': '1',
  'on': false,
  'yours': false,
};

const _speakers = [
  'Fola',
  'Arlo',
  'Cleo',
  'Finn',
  'Gero',
  'Lora',
  'Neno',
  'Olin',
  'Tari',
];

class SampleOwnerVoice {
  final Json agent = {
    'id': _asked['id'],
    'name': _name,
    'destination': 'Google',
    'provider': 'Google',
    'account': 'wordperch-antigravity',
    'paidBy': 'READER',
    'languages': <String>[],
    'voices': [
      for (final name in _speakers)
        {
          'id': name,
          'name': name,
          if (name == 'Fola') 'description': 'Clear and friendly',
        },
    ],
    'voice': 'Fola',
    'samples': false,
    'typed': false,
    'interrupts': true,
    'actions': <String>[],
    'problem': 'off',
    'turnOn': _asked,
  };

  Json turn({required bool on}) {
    if (on) {
      agent
        ..remove('problem')
        ..remove('turnOn');
    } else {
      agent['problem'] = 'off';
      agent['turnOn'] = _asked;
    }
    return {..._asked, 'on': on, 'yours': on};
  }
}
