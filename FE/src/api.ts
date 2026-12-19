export type Color = 'white' | 'black';

export interface MoveCoords {
  from_x: number;
  from_y: number;
  to_x: number;
  to_y: number;
}

export interface GameState {
  game_id: number;
  move_count: number;
  status: 'none' | 'playing' | 'over';
  axel_color: Color | null;
  winner: 'white' | 'black' | 'draw' | null;
  side_to_move: Color | null;
  /** board[y][x], y = 0 is rank 1. Uppercase = white piece, lowercase = black piece. */
  board: (string | null)[][];
  legal_moves: MoveCoords[];
  last_moved_to: { x: number; y: number } | null;
  captured_by_axel: string[];
  captured_by_opponent: string[];
}

export class UnauthorizedError extends Error {
  constructor() {
    super('Wrong password');
  }
}

async function request<T = GameState>(method: 'GET' | 'POST', path: string, body?: unknown): Promise<T> {
  const response = await fetch(path, {
    method,
    headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body)
  });
  if (response.status === 401) {
    throw new UnauthorizedError();
  }
  const data = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new Error(data.error ?? `Request failed (${response.status})`);
  }
  return data as T;
}

export const api = {
  state: () => request('GET', '/state'),
  movedOn: (gameId: number, moveCount: number) =>
    request<{ moved_on: boolean }>('GET', `/has_moved_on?game_id=${gameId}&move_no=${moveCount}`),
  startGame: (axelColor: Color) => request('POST', '/start_game', { axel_color: axelColor }),
  move: (move: MoveCoords) => request('POST', '/move', move),
  giveUp: () => request('POST', '/give_up')
};
