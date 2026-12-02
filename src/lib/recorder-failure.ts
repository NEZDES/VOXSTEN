/**
 * Structured recorder failures. A failure keeps the human-readable message
 * apart from technical detail so the UI can show a short explanation while
 * still letting the user copy the full cause chain for a bug report.
 *
 * Only diagnostic text is captured here: never transcript, audio or tokens.
 */

export type RecorderFailureKind = 'capture' | 'archive' | 'start' | 'stop';

export type RecorderFailure = {
	kind: RecorderFailureKind;
	/** Short, user-facing error message. */
	message: string;
	/** Multi-line technical report (names, messages, stack, cause chain). */
	detail: string;
	/** Milliseconds since epoch; also used to tell a new failure from a dismissed one. */
	at: number;
};

const MAX_CAUSE_DEPTH = 4;

function stringifyValue(value: unknown): string {
	if (typeof value === 'string') return value;
	if (value === undefined) return 'undefined';
	if (value === null) return 'null';
	try {
		return JSON.stringify(value);
	} catch {
		return String(value);
	}
}

/**
 * Turn any thrown value into a short message plus a technical report that
 * includes the full `cause` chain and stacks when available.
 */
export function describeError(cause: unknown): { message: string; detail: string } {
	const lines: string[] = [];
	const seen = new Set<unknown>();
	let message = '';
	let current: unknown = cause;
	for (let depth = 0; depth < MAX_CAUSE_DEPTH; depth += 1) {
		if (current === undefined || current === null || seen.has(current)) break;
		seen.add(current);
		const prefix = depth === 0 ? '' : 'Caused by: ';
		if (current instanceof Error) {
			const name = current.name || 'Error';
			const text = current.message || name;
			if (!message) message = text;
			lines.push(`${prefix}${name}: ${text}`);
			if (current.stack) lines.push(current.stack);
			current = (current as { cause?: unknown }).cause;
		} else if (typeof current === 'object' && typeof (current as { message?: unknown }).message === 'string') {
			// DOMException and similar platform errors are not `instanceof Error`.
			const name = typeof (current as { name?: unknown }).name === 'string' ? (current as { name: string }).name : 'Error';
			const text = (current as { message: string }).message;
			if (!message) message = text;
			lines.push(`${prefix}${name}: ${text}`);
			const stack = (current as { stack?: unknown }).stack;
			if (typeof stack === 'string' && stack) lines.push(stack);
			break;
		} else {
			const text = stringifyValue(current);
			if (!message) message = text;
			lines.push(`${prefix}${text}`);
			break;
		}
	}
	if (!message) message = 'Unknown recorder error';
	return { message, detail: lines.join('\n') };
}

export function createRecorderFailure(
	kind: RecorderFailureKind,
	cause: unknown,
	at: number = Date.now()
): RecorderFailure {
	const { message, detail } = describeError(cause);
	return { kind, message, detail, at };
}

/**
 * Stable, copy-pasteable report for support. Headings stay in English so the
 * text is searchable regardless of the UI language.
 */
export function formatRecorderFailure(failure: RecorderFailure): string {
	return [
		'Voxsten recording failure',
		`Kind: ${failure.kind}`,
		`Time: ${new Date(failure.at).toISOString()}`,
		`Message: ${failure.message}`,
		'',
		'Technical details:',
		failure.detail || '(none)'
	].join('\n');
}

/**
 * A dismissed failure stays dismissed until a genuinely newer one arrives;
 * polling the same session state must not resurrect it.
 */
export function isVisibleRecorderFailure(
	failure: RecorderFailure | null | undefined,
	dismissedAt: number
): failure is RecorderFailure {
	return Boolean(failure) && (failure as RecorderFailure).at > dismissedAt;
}
