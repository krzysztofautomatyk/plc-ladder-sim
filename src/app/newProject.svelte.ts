/** Whether the window asks for the name and the PLC of a new project. */
export const newProject = $state({ asking: false });

export const askNewProject = () => {
  newProject.asking = true;
};
