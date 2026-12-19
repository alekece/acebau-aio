/** A 3D file format the model viewer shows. */
export type ModelFormat = '3mf' | 'stl';

/** The viewer for an upload's original extension, or `undefined` if it has no 3D view. */
export function modelFormat(extension: string | null | undefined): ModelFormat | undefined {
	return extension === '3mf' || extension === 'stl' ? extension : undefined;
}
