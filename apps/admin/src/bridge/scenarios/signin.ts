import { rossi } from '../../list/sample';
import { emptyMockData, type MockData, type Scenario } from '../mock';

/** No account yet, and the first invite is already used: «Per vedere le persone entra con il tuo account». */
export const scenario: Scenario = {
  name: 'signin',
  route: '/server/rossi/people',
  get data(): MockData {
    return {
      ...emptyMockData(),
      servers: [rossi()],
      account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
      libraries: [{ id: 'lib1', name: 'Libreria Rossi' }],
      errors: { ownerInvite: 'setup_closed' },
    };
  },
};
